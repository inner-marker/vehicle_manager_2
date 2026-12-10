//! Managing the household's users: Admin mode only (plan §6, decisions #045, #046).
//!
//! Every function checks that the signed-in user may manage users (the household's Admin, in
//! Admin mode), makes its changes through the command pipeline with that Admin recorded as
//! the actor, and refuses anything that would leave the household without an enabled Admin.
//!
//! **Temporary passwords** are made here, never typed by an Admin: 12 characters from the
//! setup code's alphabet, shown once, e.g. `QX7M-K2PD-9WRT` (typed exactly as shown). The user
//! must choose their own at their next sign-in.

use domain::access::{
    Actor, AdminAction, GrantTarget, Role, RoleGrant, RoleGrantId, RoleGrantPatch, leaves_an_admin,
    permits_admin,
};
use domain::api::{AccountStatus, UserAdminOutcome, UserSummary};
use domain::command::Change;
use domain::log_area;
use domain::time::Clock;
use domain::user::{User, UserId, UserPatch, Username, check_display_name};
use storage::Database;
use storage::users::{RoleGrantWriter, StoredUser, UserWriter};

use crate::codes::{group_by_four, random_code};
use crate::commands::{ApplyError, issue};
use crate::health::Health;
use crate::ids::new_id;
use crate::passwords::hash_password;
use crate::sessions::SignedIn;
use domain::secret::Secret;

/// Characters in a temporary password (before the dashes): 12, the minimum password length.
const TEMPORARY_PASSWORD_CHARS: usize = 12;

/// Who is acting, and the server state they act in.
pub struct AdminContext<'a> {
    /// The database.
    pub database: &'a Database,
    /// The signed-in Admin.
    pub admin: &'a SignedIn,
    /// The server's health.
    pub health: Health,
    /// The real clock.
    pub clock: &'a (dyn Clock + Sync),
}

impl AdminContext<'_> {
    /// Whether the signed-in person may manage users: the household's Admin, in Admin mode.
    pub(crate) fn allowed(&self) -> bool {
        permits_admin(
            &self.admin.grants,
            self.admin.mode,
            AdminAction::ManageUsers,
        )
    }

    fn actor(&self) -> Actor {
        Actor {
            user: self.admin.user,
            mode: self.admin.mode,
        }
    }

    async fn issue_user(&self, change: Change<User>) -> Result<(), ApplyError> {
        issue(
            self.database,
            &UserWriter,
            change,
            self.admin.device,
            Some(self.actor()),
            self.health,
            self.clock,
        )
        .await
        .map(|_| ())
    }

    async fn issue_grant(&self, change: Change<RoleGrant>) -> Result<(), ApplyError> {
        issue(
            self.database,
            &RoleGrantWriter,
            change,
            self.admin.device,
            Some(self.actor()),
            self.health,
            self.clock,
        )
        .await
        .map(|_| ())
    }
}

/// Logs a failure and turns it into [`UserAdminOutcome::Unavailable`].
fn unavailable(what: &str, error: &dyn std::fmt::Display) -> UserAdminOutcome {
    tracing::error!(target: log_area::AUTH, %error, what, "user management failed");
    UserAdminOutcome::Unavailable
}

/// Everyone, for the Users screen.
pub async fn list_users(context: &AdminContext<'_>) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    let (users, grants) = match (
        context.database.users().await,
        context.database.all_grants().await,
    ) {
        (Ok(users), Ok(grants)) => (users, grants),
        (Err(error), _) | (_, Err(error)) => return unavailable("list", &error),
    };
    let now = context.clock.now();
    // Email addresses (phaseplan-6.md 4h), the server's own.
    let emails: std::collections::HashMap<UserId, String> =
        match context.database.user_emails().await {
            Ok(emails) => emails.into_iter().collect(),
            Err(error) => return unavailable("list", &error),
        };
    let mut summaries = Vec::with_capacity(users.len());
    for stored in &users {
        let mut one = summary(stored, &users, &grants, context.admin.user);
        one.email = emails.get(&stored.id).cloned();
        // How many devices they're signed in on (phaseplan-3.md 2e).
        one.devices = match context.database.signed_in_devices_of(stored.id, now).await {
            Ok(devices) => u32::try_from(devices.len()).unwrap_or(u32::MAX),
            Err(error) => return unavailable("list", &error),
        };
        summaries.push(one);
    }
    UserAdminOutcome::Users { users: summaries }
}

/// One user's summary: their role on all assets, and whether they're the last enabled Admin.
fn summary(
    stored: &StoredUser,
    users: &[StoredUser],
    grants: &[(RoleGrantId, RoleGrant)],
    you: UserId,
) -> UserSummary {
    let role_on_all = grants
        .iter()
        .filter(|(_, grant)| grant.user == stored.id && grant.target == GrantTarget::AllAssets)
        .map(|(_, grant)| grant.role)
        .max();
    // The highest role on each target: all vehicles first, then groups, then vehicles.
    let mut roles: Vec<(GrantTarget, Role)> = Vec::new();
    for (_, grant) in grants.iter().filter(|(_, grant)| grant.user == stored.id) {
        match roles.iter_mut().find(|(target, _)| *target == grant.target) {
            Some((_, role)) => *role = (*role).max(grant.role),
            None => roles.push((grant.target, grant.role)),
        }
    }
    roles.sort_by_key(|(target, _)| target_order(*target));
    let custom_roles = grants
        .iter()
        .filter(|(_, grant)| grant.user == stored.id)
        .filter_map(|(_, grant)| grant.custom.map(|custom| (grant.target, custom.role)))
        .collect();
    // The last Admin: without this user, no enabled household Admin would remain.
    let others: Vec<RoleGrant> = grants
        .iter()
        .map(|(_, grant)| *grant)
        .filter(|grant| grant.user != stored.id)
        .collect();
    let is_admin = role_on_all == Some(Role::Admin) && !stored.user.disabled;
    let is_last_admin = is_admin && !leaves_an_admin(&others, |user| is_enabled(users, user));
    UserSummary {
        id: stored.id,
        username: stored.user.username.clone(),
        display_name: stored.user.display_name.clone(),
        status: if stored.user.disabled {
            AccountStatus::Disabled
        } else if stored.user.must_change_password {
            AccountStatus::TemporaryPassword
        } else {
            AccountStatus::Active
        },
        role_on_all,
        roles,
        custom_roles,
        is_you: stored.id == you,
        is_last_admin,
        devices: 0,
        email: None,
    }
}

/// Sorts roles: all vehicles, then groups, then vehicles (each kind in ID order).
const fn target_order(target: GrantTarget) -> (u8, Option<[u8; 16]>) {
    match target {
        GrantTarget::AllAssets => (0, None),
        GrantTarget::Group(id) => (1, Some(id.to_bytes())),
        GrantTarget::Asset(id) => (2, Some(id.to_bytes())),
    }
}

fn is_enabled(users: &[StoredUser], user: UserId) -> bool {
    users
        .iter()
        .any(|stored| stored.id == user && !stored.user.disabled)
}

/// A new temporary password, and its hash.
pub(crate) async fn temporary_password() -> Result<(Secret, String), String> {
    let password = Secret::new(group_by_four(
        &random_code(TEMPORARY_PASSWORD_CHARS).map_err(|error| error.to_string())?,
    ));
    let hash = hash_password(password.clone())
        .await
        .map_err(|error| error.to_string())?;
    Ok((password, hash))
}

/// Adds a user with `role` on all assets and a temporary password, which is returned.
pub async fn add_user(
    context: &AdminContext<'_>,
    username: &str,
    display_name: &str,
    role: Role,
) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    let username = match Username::parse(username) {
        Ok(username) => username,
        Err(reason) => return UserAdminOutcome::InvalidUsername { reason },
    };
    let display_name = match check_display_name(display_name) {
        Ok(name) => name,
        Err(reason) => return UserAdminOutcome::InvalidDisplayName { reason },
    };
    match context.database.user_by_username(&username).await {
        Ok(Some(_)) => return UserAdminOutcome::UsernameTaken,
        Ok(None) => {}
        Err(error) => return unavailable("add", &error),
    }
    let (password, hash) = match temporary_password().await {
        Ok(pair) => pair,
        Err(error) => return unavailable("add", &error),
    };
    let (Ok(user_id), Ok(grant_id)) = (new_id(context.clock.now()), new_id(context.clock.now()))
    else {
        return unavailable("add", &"no random bytes for IDs");
    };
    let user = User {
        username,
        display_name,
        disabled: false,
        must_change_password: true,
    };
    let grant = RoleGrant {
        custom: None,
        user: user_id,
        target: GrantTarget::AllAssets,
        role,
    };
    if let Err(error) = context
        .issue_user(Change::Create {
            id: user_id,
            values: UserPatch::all(user),
        })
        .await
    {
        return unavailable("add", &error);
    }
    if let Err(error) = context
        .issue_grant(Change::Create {
            id: grant_id,
            values: RoleGrantPatch::all(grant),
        })
        .await
    {
        return unavailable("add", &error);
    }
    if let Err(error) = context
        .database
        .set_password_hash(user_id, &hash, context.clock.now())
        .await
    {
        return unavailable("add", &error);
    }
    tracing::info!(target: log_area::AUTH, user = %user_id, ?role, by = %context.admin.user, "user added");
    UserAdminOutcome::TemporaryPassword { password }
}

/// Changes `user`'s username and display name (the household's Admin, in Admin mode; #44).
/// A new username works from their next sign-in; their sessions and paired desktops keep
/// working, and records keep pointing at them.
pub async fn rename(
    context: &AdminContext<'_>,
    user: UserId,
    username: &str,
    display_name: &str,
) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    rename_user(context, user, username, display_name).await
}

/// Changes the signed-in person's own username and display name, if the household lets
/// people change their own (`household`'s `own_names`, #091; off unless the Admin turns it on).
pub async fn rename_me(
    context: &AdminContext<'_>,
    household: domain::preferences::PreferencesId,
    username: &str,
    display_name: &str,
) -> UserAdminOutcome {
    let allowed = match context.database.preference_choices(household).await {
        Ok(choices) => choices.own_names.unwrap_or(false),
        Err(error) => return unavailable("rename", &error),
    };
    if !allowed {
        return UserAdminOutcome::NotAllowed;
    }
    rename_user(context, context.admin.user, username, display_name).await
}

/// Checks and saves a new username and display name for `user` (only what changed).
async fn rename_user(
    context: &AdminContext<'_>,
    user: UserId,
    username: &str,
    display_name: &str,
) -> UserAdminOutcome {
    let username = match Username::parse(username) {
        Ok(username) => username,
        Err(reason) => return UserAdminOutcome::InvalidUsername { reason },
    };
    let display_name = match check_display_name(display_name) {
        Ok(name) => name,
        Err(reason) => return UserAdminOutcome::InvalidDisplayName { reason },
    };
    let current = match context.database.user(user).await {
        Ok(Some(stored)) => stored.user,
        Ok(None) => return UserAdminOutcome::NotFound,
        Err(error) => return unavailable("rename", &error),
    };
    match context.database.user_by_username(&username).await {
        Ok(Some(other)) if other.id != user => return UserAdminOutcome::UsernameTaken,
        Ok(_) => {}
        Err(error) => return unavailable("rename", &error),
    }
    let patch = UserPatch {
        username: (username != current.username).then_some(username),
        display_name: (display_name != current.display_name).then_some(display_name),
        ..UserPatch::default()
    };
    if domain::command::Patch::changed_fields(&patch).is_empty() {
        return UserAdminOutcome::Done;
    }
    if let Err(error) = context.issue_user(Change::Update { id: user, patch }).await {
        return unavailable("rename", &error);
    }
    tracing::info!(target: log_area::AUTH, %user, by = %context.admin.user, "username or display name changed");
    UserAdminOutcome::Done
}

/// Sets `user`'s role on all assets (`None` removes it). Refused if it would leave no Admin.
pub async fn set_role_on_all(
    context: &AdminContext<'_>,
    user: UserId,
    role: Option<Role>,
) -> UserAdminOutcome {
    set_role(context, user, GrantTarget::AllAssets, role).await
}

/// Whether `target` names something that exists: all vehicles, a group, or a vehicle.
async fn target_exists(database: &Database, target: GrantTarget) -> Result<bool, String> {
    match target {
        GrantTarget::AllAssets => Ok(true),
        GrantTarget::Group(id) => database
            .groups()
            .await
            .map(|groups| groups.iter().any(|(group, _)| *group == id))
            .map_err(|error| error.to_string()),
        GrantTarget::Asset(id) => database
            .asset(id)
            .await
            .map(|asset| asset.is_some())
            .map_err(|error| error.to_string()),
    }
}

/// Sets `user`'s role on `target`: all vehicles, a group, or one vehicle (`None` removes it,
/// #058). Refused if it would leave no Admin.
pub async fn set_role(
    context: &AdminContext<'_>,
    user: UserId,
    target: GrantTarget,
    role: Option<Role>,
) -> UserAdminOutcome {
    replace_grant(context, user, target, role.map(|role| (role, None))).await
}

/// Gives `user` the household's custom role `custom` on `target` (#091), in place of what
/// they had there.
pub async fn set_custom_role(
    context: &AdminContext<'_>,
    user: UserId,
    target: GrantTarget,
    custom: domain::custom_role::CustomRoleId,
) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    let permissions = match context.database.custom_role(custom).await {
        Ok(Some(kept)) => kept.permissions,
        Ok(None) => return UserAdminOutcome::NotFound,
        Err(error) => return unavailable("role", &error),
    };
    let grant = domain::access::CustomGrant {
        role: custom,
        permissions,
    };
    replace_grant(context, user, target, Some((Role::Viewer, Some(grant)))).await
}

/// Replaces `user`'s grant on `target` with `role` (and a custom role), or removes it.
async fn replace_grant(
    context: &AdminContext<'_>,
    user: UserId,
    target: GrantTarget,
    role: Option<(Role, Option<domain::access::CustomGrant>)>,
) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    match target_exists(context.database, target).await {
        Ok(true) => {}
        Ok(false) => return UserAdminOutcome::NotFound,
        Err(error) => return unavailable("role", &error),
    }
    let (users, grants) = match (
        context.database.users().await,
        context.database.all_grants().await,
    ) {
        (Ok(users), Ok(grants)) => (users, grants),
        (Err(error), _) | (_, Err(error)) => return unavailable("role", &error),
    };
    if !users.iter().any(|stored| stored.id == user) {
        return UserAdminOutcome::NotFound;
    }
    let (theirs, others): (Vec<_>, Vec<_>) = grants
        .into_iter()
        .partition(|(_, grant)| grant.user == user && grant.target == target);
    let new_grant = role.map(|(role, custom)| RoleGrant {
        user,
        target,
        role,
        custom,
    });
    let mut after: Vec<RoleGrant> = others.iter().map(|(_, grant)| *grant).collect();
    after.extend(new_grant);
    if !leaves_an_admin(&after, |id| is_enabled(&users, id)) {
        return UserAdminOutcome::LastAdmin;
    }
    // A role change is a delete plus a create: one clear entry each in the history (#045).
    for (id, _) in theirs {
        if let Err(error) = context.issue_grant(Change::Delete { id }).await {
            return unavailable("role", &error);
        }
    }
    if let Some(grant) = new_grant {
        let Ok(id) = new_id(context.clock.now()) else {
            return unavailable("role", &"no random bytes for an ID");
        };
        if let Err(error) = context
            .issue_grant(Change::Create {
                id,
                values: RoleGrantPatch::all(grant),
            })
            .await
        {
            return unavailable("role", &error);
        }
    }
    tracing::info!(target: log_area::AUTH, %user, ?target, role = ?new_grant.map(|grant| grant.role), custom = ?new_grant.and_then(|grant| grant.custom).map(|custom| custom.role), by = %context.admin.user, "role changed");
    UserAdminOutcome::Done
}

/// Disables (or enables again) `user`. Disabling signs them out everywhere, and is refused if
/// it would leave no Admin.
pub async fn set_disabled(
    context: &AdminContext<'_>,
    user: UserId,
    disabled: bool,
) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    let (users, grants) = match (
        context.database.users().await,
        context.database.all_grants().await,
    ) {
        (Ok(users), Ok(grants)) => (users, grants),
        (Err(error), _) | (_, Err(error)) => return unavailable("disable", &error),
    };
    if !users.iter().any(|stored| stored.id == user) {
        return UserAdminOutcome::NotFound;
    }
    let grants: Vec<RoleGrant> = grants.into_iter().map(|(_, grant)| grant).collect();
    if disabled && !leaves_an_admin(&grants, |id| id != user && is_enabled(&users, id)) {
        return UserAdminOutcome::LastAdmin;
    }
    let patch = UserPatch {
        disabled: Some(disabled),
        ..UserPatch::default()
    };
    if let Err(error) = context.issue_user(Change::Update { id: user, patch }).await {
        return unavailable("disable", &error);
    }
    if disabled && let Err(error) = context.database.delete_sessions_of(user).await {
        return unavailable("disable", &error);
    }
    tracing::info!(target: log_area::AUTH, %user, disabled, by = %context.admin.user, "user enabled or disabled");
    UserAdminOutcome::Done
}

/// Gives `user` a new temporary password (returned), which they must change at their next
/// sign-in, and signs them out everywhere.
pub async fn reset_password(context: &AdminContext<'_>, user: UserId) -> UserAdminOutcome {
    if !context.allowed() {
        return UserAdminOutcome::NotAllowed;
    }
    match context.database.user(user).await {
        Ok(Some(_)) => {}
        Ok(None) => return UserAdminOutcome::NotFound,
        Err(error) => return unavailable("reset", &error),
    }
    let (password, hash) = match temporary_password().await {
        Ok(pair) => pair,
        Err(error) => return unavailable("reset", &error),
    };
    if let Err(error) = context
        .database
        .set_password_hash(user, &hash, context.clock.now())
        .await
    {
        return unavailable("reset", &error);
    }
    let patch = UserPatch {
        must_change_password: Some(true),
        ..UserPatch::default()
    };
    if let Err(error) = context.issue_user(Change::Update { id: user, patch }).await {
        return unavailable("reset", &error);
    }
    if let Err(error) = context.database.delete_sessions_of(user).await {
        return unavailable("reset", &error);
    }
    tracing::info!(target: log_area::AUTH, %user, by = %context.admin.user, "password reset to a temporary one");
    UserAdminOutcome::TemporaryPassword { password }
}
