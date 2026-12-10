//! Who may do what: roles, role grants, active modes, and the permission check
//! (plan §6 "Users, roles & permissions", decisions #019, #045).
//!
//! - A **role** (Viewer < Driver < Maintainer < Admin) includes every lower one.
//! - A **grant** gives a user a role on **one asset**, on **one group** of assets (#052), or on
//!   **all assets** (#045). A user's role on an asset is the highest of every grant that covers
//!   it, so the check needs the asset's group too ([`AssetScope`]).
//! - The **active mode** (Driver, Maintainer, Admin) caps what the user can do right now,
//!   whatever their roles: least privilege by default. Sign-in starts in Driver mode.
//! - **Admin-wide actions** (users, adding assets, server operations) need the Admin role on
//!   *all* assets and Admin mode; being Admin of one vehicle doesn't make someone the
//!   household's Admin.
//! - There is **always at least one Admin** ([`leaves_an_admin`]).
//!
//! The same checks run on devices (instant feedback) and on the server (enforcement).
//!
//! # Examples
//!
//! ```
//! use domain::access::{
//!     ActiveMode, AssetAction, AssetScope, GrantTarget, Role, RoleGrant, permits_on_asset,
//! };
//! use domain::id::Id;
//! use domain::time::UnixMillis;
//!
//! let at = UnixMillis::from_millis(1_700_000_000_000);
//! let user = Id::generate(at, [1; 10]).unwrap();
//! let truck = AssetScope {
//!     id: Id::generate(at, [2; 10]).unwrap(),
//!     group: Id::generate(at, [3; 10]).unwrap(),
//! };
//! let grants = [RoleGrant { user, target: GrantTarget::AllAssets, role: Role::Maintainer, custom: None }];
//!
//! // A Maintainer can log maintenance, but only once they switch to Maintainer mode.
//! assert!(!permits_on_asset(&grants, ActiveMode::Driver, AssetAction::LogMaintenance, truck));
//! assert!(permits_on_asset(&grants, ActiveMode::Maintainer, AssetAction::LogMaintenance, truck));
//! ```

use serde::{Deserialize, Serialize};

use crate::command::{Patch, Record};
use crate::group::GroupId;
use crate::id::{AssetId, Id};
use crate::meter::EventKind;
use crate::user::UserId;

/// A role, from least to most powerful; each includes every lower one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    /// Read-only.
    Viewer,
    /// Fuel-ups, readings, and opening squawks.
    Driver,
    /// Maintenance and repairs, squawk sign-off, and maintenance setup.
    Maintainer,
    /// Everything, including users, vehicles, and server operations.
    Admin,
}

/// What a grant covers.
// The serialized field holding the target's ID is named `asset` for every kind, a group's
// too: it was named when only assets could be targets, and renaming it would break commands
// already stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "asset", rename_all = "kebab-case")]
pub enum GrantTarget {
    /// Every asset, including ones added later.
    AllAssets,
    /// One asset.
    Asset(AssetId),
    /// Every asset in one group, including ones added or moved there later (#052).
    Group(GroupId),
}

/// An asset as the permission check sees it: its ID and the group it's in now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetScope {
    /// The asset.
    pub id: AssetId,
    /// Its group.
    pub group: GroupId,
}

impl GrantTarget {
    /// Whether this target covers `asset`.
    #[must_use]
    pub fn covers(self, asset: AssetScope) -> bool {
        match self {
            Self::AllAssets => true,
            Self::Asset(target) => target == asset.id,
            Self::Group(group) => group == asset.group,
        }
    }
}

/// A set of vehicle actions: a custom role's permissions (#091). Stored and sent as a list
/// of the actions' names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<AssetAction>")]
pub struct Permissions(u16);

impl Permissions {
    /// No actions.
    pub const NONE: Self = Self(0);

    /// The set of `actions`.
    #[must_use]
    pub fn of(actions: &[AssetAction]) -> Self {
        Self(actions.iter().fold(0, |bits, action| bits | action.bit()))
    }

    /// Every action a built-in `role` allows (each at or below it).
    #[must_use]
    pub fn of_role(role: Role) -> Self {
        Self::of(
            &AssetAction::ALL
                .into_iter()
                .filter(|action| action.required_role() <= role)
                .collect::<Vec<_>>(),
        )
    }

    /// Whether it holds `action`.
    #[must_use]
    pub const fn contains(self, action: AssetAction) -> bool {
        self.0 & action.bit() != 0
    }

    /// Both sets together.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Its actions, in [`AssetAction::ALL`]'s order.
    #[must_use]
    pub fn actions(self) -> Vec<AssetAction> {
        AssetAction::ALL
            .into_iter()
            .filter(|action| self.contains(*action))
            .collect()
    }

    /// Whether it lets its holder do `action` in `mode`: it holds the action, and the action's
    /// level is within the mode (viewing whatever the mode).
    #[must_use]
    pub fn allows(self, mode: ActiveMode, action: AssetAction) -> bool {
        let level_ok = action == AssetAction::View || action.required_role() <= mode.cap();
        level_ok && self.contains(action)
    }

    /// The highest level among its actions (viewing aside): what modes its holder needs.
    #[must_use]
    pub fn highest_level(self) -> Option<Role> {
        self.actions()
            .into_iter()
            .filter(|action| *action != AssetAction::View)
            .map(AssetAction::required_role)
            .max()
    }
}

impl From<Vec<AssetAction>> for Permissions {
    fn from(actions: Vec<AssetAction>) -> Self {
        Self::of(&actions)
    }
}

/// Permissions as stored: their names (phaseplan-6.md 6c). A name this app doesn't know (one a
/// newer app added) is skipped, so a role holding it still reads, with the permissions this
/// app knows.
impl From<Vec<String>> for Permissions {
    fn from(names: Vec<String>) -> Self {
        // Each name read as an action, as its serde name; unknown ones dropped.
        let known: Vec<AssetAction> = names
            .into_iter()
            .filter_map(|name| serde_json::from_value(serde_json::Value::String(name)).ok())
            .collect();
        Self::of(&known)
    }
}

impl From<Permissions> for Vec<AssetAction> {
    fn from(permissions: Permissions) -> Self {
        permissions.actions()
    }
}

/// A grant of a household's custom role (#091): which role, and what it allows, read with
/// the grant (the role's permissions as they are now).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CustomGrant {
    /// The custom role.
    pub role: crate::custom_role::CustomRoleId,
    /// What it allows now.
    pub permissions: Permissions,
}

/// One role for one user on one target. A user can have several; they add up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoleGrant {
    /// Who.
    pub user: UserId,
    /// On what.
    pub target: GrantTarget,
    /// Which role: a built-in one, or [`Role::Viewer`] with a custom role in [`Self::custom`].
    pub role: Role,
    /// A household's custom role (#091), in place of a built-in one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomGrant>,
}

/// The mode a user is working in. It caps their permissions: least privilege by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActiveMode {
    /// The starting mode: fuel-ups, readings, squawks.
    Driver,
    /// Maintenance work.
    Maintainer,
    /// Administration; needs a confirmation to enter and times out.
    Admin,
}

impl ActiveMode {
    /// The highest role this mode allows.
    #[must_use]
    pub const fn cap(self) -> Role {
        match self {
            Self::Driver => Role::Driver,
            Self::Maintainer => Role::Maintainer,
            Self::Admin => Role::Admin,
        }
    }
}

/// Something done to one asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetAction {
    /// See the asset and its history.
    View,
    /// Log a fuel-up.
    LogFuel,
    /// Log a meter reading.
    LogReading,
    /// Open a squawk.
    OpenSquawk,
    /// Log a maintenance or repair event.
    LogMaintenance,
    /// Sign off or defer a squawk.
    DispositionSquawk,
    /// Change meters, intervals, service bundles, or required readings.
    ConfigureMaintenance,
    /// Change, finalize, or correct someone else's events (milestone 6, choice 10). Anyone
    /// may do these to their own, while they may still log that kind of event.
    ManageEvents,
    /// Keep a reading that doesn't fit its neighbours in time, with a reason (choice 3).
    OverrideReadings,
    /// Edit the asset's own details, archive or delete it.
    ManageAsset,
    /// Keep a photo's original file as taken (#036), if the household allows it.
    KeepOriginals,
    /// Add, renew, and remove official documents and license plates (milestone 8, choice 7).
    ManageDocuments,
    /// Send the asset out for service and record its return (milestone 9, #067).
    SendOut,
    /// Record how the asset was acquired or disposed of: they change what the household owns
    /// (#067).
    RecordOwnership,
    /// Export the vehicle as a file (phaseplan-6.md 6c, #093): everything about it, including
    /// policy and registration numbers.
    ExportVehicle,
}

impl AssetAction {
    /// Every action, in a fixed order (each one's bit in [`Permissions`] is its place here, so
    /// never reorder; add new ones at the end).
    pub const ALL: [Self; 15] = [
        Self::View,
        Self::LogFuel,
        Self::LogReading,
        Self::OpenSquawk,
        Self::LogMaintenance,
        Self::DispositionSquawk,
        Self::ConfigureMaintenance,
        Self::ManageEvents,
        Self::OverrideReadings,
        Self::ManageAsset,
        Self::KeepOriginals,
        Self::ManageDocuments,
        Self::SendOut,
        Self::RecordOwnership,
        Self::ExportVehicle,
    ];

    /// Its bit in [`Permissions`].
    const fn bit(self) -> u16 {
        let mut index = 0;
        while index < Self::ALL.len() {
            if Self::ALL[index] as u8 == self as u8 {
                break;
            }
            index += 1;
        }
        1 << index
    }

    /// Whether a custom role may hold it (#091): the Driver- and Maintainer-level ones, not the
    /// Admin's.
    #[must_use]
    pub const fn customisable(self) -> bool {
        !matches!(self.required_role(), Role::Admin)
    }

    /// The lowest role that may do this.
    #[must_use]
    pub const fn required_role(self) -> Role {
        match self {
            Self::View => Role::Viewer,
            Self::LogFuel | Self::LogReading | Self::OpenSquawk => Role::Driver,
            Self::LogMaintenance
            | Self::DispositionSquawk
            | Self::ConfigureMaintenance
            | Self::ManageEvents
            | Self::KeepOriginals
            | Self::ManageDocuments
            | Self::SendOut
            | Self::ExportVehicle => Role::Maintainer,
            Self::ManageAsset | Self::OverrideReadings | Self::RecordOwnership => Role::Admin,
        }
    }

    /// What logging an event of `kind` needs.
    #[must_use]
    pub const fn to_log(kind: EventKind) -> Self {
        match kind {
            EventKind::Fuel => Self::LogFuel,
            EventKind::Reading => Self::LogReading,
            EventKind::Maintenance | EventKind::Repair => Self::LogMaintenance,
            EventKind::SentOut | EventKind::Returned => Self::SendOut,
            EventKind::Acquired | EventKind::Disposed => Self::RecordOwnership,
        }
    }
}

/// Something done to the household as a whole: needs Admin on all assets, in Admin mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdminAction {
    /// Add, change, disable users, and grant or remove roles.
    ManageUsers,
    /// Add a new asset.
    AddAsset,
    /// Add, rename, and remove groups, and move assets between them (which changes who can
    /// see them).
    ManageGroups,
    /// Change server-wide settings and defaults.
    ManageServerSettings,
    /// Server operations (e.g. rebuild from a device).
    ServerOperations,
}

/// Who made a change, and in which mode: recorded with every command for the audit trail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Actor {
    /// The user.
    pub user: UserId,
    /// Their active mode at the time.
    pub mode: ActiveMode,
}

impl RoleGrant {
    /// What this grant allows, whatever the mode: a built-in role's actions, or a custom
    /// role's (always with viewing).
    #[must_use]
    pub fn permissions(&self) -> Permissions {
        match self.custom {
            Some(custom) => custom
                .permissions
                .union(Permissions::of(&[AssetAction::View])),
            None => Permissions::of_role(self.role),
        }
    }

    /// Whether this grant lets its holder do `action` in `mode` (on what it covers). Viewing
    /// isn't limited by mode; every other action needs a mode at or above its level.
    #[must_use]
    pub fn allows(&self, mode: ActiveMode, action: AssetAction) -> bool {
        self.permissions().allows(mode, action)
    }
}

/// Everything the user's grants allow on `asset`, whatever the mode (screens then hide what
/// the mode doesn't allow; #069, #091).
#[must_use]
pub fn permissions_on(grants: &[RoleGrant], asset: AssetScope) -> Permissions {
    grants
        .iter()
        .filter(|grant| grant.target.covers(asset))
        .fold(Permissions::NONE, |all, grant| {
            all.union(grant.permissions())
        })
}

/// Whether the user, in `mode`, may do `action` on at least one vehicle (for household-wide
/// things tied to a vehicle permission, e.g. shops and rates with changing setups; #091).
#[must_use]
pub fn permits_anywhere(grants: &[RoleGrant], mode: ActiveMode, action: AssetAction) -> bool {
    grants.iter().any(|grant| grant.allows(mode, action))
}

/// The user's role on `asset`: the highest of the grants that cover it, or `None`.
/// `grants` are this user's own grants.
#[must_use]
pub fn role_on(grants: &[RoleGrant], asset: AssetScope) -> Option<Role> {
    grants
        .iter()
        .filter(|grant| grant.target.covers(asset))
        .map(|grant| grant.role)
        .max()
}

/// The highest role the user holds anywhere.
#[must_use]
pub fn highest_role(grants: &[RoleGrant]) -> Option<Role> {
    grants.iter().map(|grant| grant.role).max()
}

/// Whether the user is the household's Admin: Admin on all assets.
#[must_use]
pub fn is_household_admin(grants: &[RoleGrant]) -> bool {
    grants
        .iter()
        .any(|grant| grant.role == Role::Admin && grant.target == GrantTarget::AllAssets)
}

/// The modes the user may switch to: Driver for anyone above Viewer, Maintainer for anyone
/// who is a Maintainer somewhere, Admin only for the household's Admin. Empty for a
/// Viewer-only user, who works read-only.
#[must_use]
pub fn available_modes(grants: &[RoleGrant]) -> Vec<ActiveMode> {
    // The highest level any grant reaches: a built-in role's own, a custom role's highest
    // permission (#091).
    let highest = grants
        .iter()
        .filter_map(|grant| match grant.custom {
            Some(custom) => custom.permissions.highest_level(),
            None => Some(grant.role),
        })
        .max();
    [
        (ActiveMode::Driver, highest >= Some(Role::Driver)),
        (ActiveMode::Maintainer, highest >= Some(Role::Maintainer)),
        (ActiveMode::Admin, is_household_admin(grants)),
    ]
    .into_iter()
    .filter_map(|(mode, allowed)| allowed.then_some(mode))
    .collect()
}

/// Whether the user, in `mode`, may do `action` on `asset`. Viewing needs only a grant; every
/// other action needs both the role on that asset and a mode that allows it.
#[must_use]
pub fn permits_on_asset(
    grants: &[RoleGrant],
    mode: ActiveMode,
    action: AssetAction,
    asset: AssetScope,
) -> bool {
    grants
        .iter()
        .filter(|grant| grant.target.covers(asset))
        .any(|grant| grant.allows(mode, action))
}

/// Whether the user, in `mode`, may do a household-wide `action`.
#[must_use]
pub fn permits_admin(grants: &[RoleGrant], mode: ActiveMode, _action: AdminAction) -> bool {
    mode == ActiveMode::Admin && is_household_admin(grants)
}

/// Whether at least one enabled user would still be the household's Admin after a change.
/// `grants` are everyone's grants after the change; `is_enabled` says which users can sign in.
/// The server refuses any change (removing a grant, demoting, disabling, deleting a user)
/// for which this is false.
#[must_use]
pub fn leaves_an_admin(grants: &[RoleGrant], is_enabled: impl Fn(UserId) -> bool) -> bool {
    grants.iter().any(|grant| {
        grant.role == Role::Admin
            && grant.target == GrantTarget::AllAssets
            && is_enabled(grant.user)
    })
}

/// How one person's access to an asset changes when it moves to another group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AccessChange {
    /// Whose access.
    pub user: UserId,
    /// Their role on the asset in its current group (`None`: no access).
    pub before: Option<Role>,
    /// Their role on it in the new group.
    pub after: Option<Role>,
}

/// Who gains, loses, or changes access when `asset` moves from group `from` to group `to`,
/// shown before the move is confirmed (#052). `grants` are everyone's grants. People whose
/// role doesn't change are left out; the list is in user order.
#[must_use]
pub fn access_change(
    grants: &[RoleGrant],
    asset: AssetId,
    from: GroupId,
    to: GroupId,
) -> Vec<AccessChange> {
    let before_scope = AssetScope {
        id: asset,
        group: from,
    };
    let after_scope = AssetScope {
        id: asset,
        group: to,
    };
    let mut users: Vec<UserId> = grants.iter().map(|grant| grant.user).collect();
    users.sort_unstable();
    users.dedup();
    // Each person's role before and after, keeping only those it changes for.
    users
        .into_iter()
        .filter_map(|user| {
            let theirs: Vec<RoleGrant> = grants
                .iter()
                .filter(|grant| grant.user == user)
                .copied()
                .collect();
            let before = role_on(&theirs, before_scope);
            let after = role_on(&theirs, after_scope);
            (before != after).then_some(AccessChange {
                user,
                before,
                after,
            })
        })
        .collect()
}

/// The changeable fields of a [`RoleGrant`]. Grants are created and deleted, never edited:
/// changing someone's role is a delete plus a create, so it's one clear entry in the history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleGrantPatch {
    /// See [`RoleGrant::user`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<UserId>,
    /// See [`RoleGrant::target`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<GrantTarget>,
    /// See [`RoleGrant::role`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// See [`RoleGrant::custom`]: the custom role's ID (its permissions are read with it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_role: Option<crate::custom_role::CustomRoleId>,
}

impl RoleGrantPatch {
    /// Every field of `grant`, for creating it.
    #[must_use]
    pub fn all(grant: RoleGrant) -> Self {
        Self {
            user: Some(grant.user),
            target: Some(grant.target),
            role: Some(grant.role),
            custom_role: grant.custom.map(|custom| custom.role),
        }
    }
}

impl Patch for RoleGrantPatch {
    fn changed_fields(&self) -> Vec<&'static str> {
        [
            ("user", self.user.is_some()),
            ("target", self.target.is_some()),
            ("role", self.role.is_some()),
            ("custom_role", self.custom_role.is_some()),
        ]
        .into_iter()
        .filter_map(|(field, set)| set.then_some(field))
        .collect()
    }

    fn keep_only(&mut self, fields: &[&str]) {
        if !fields.contains(&"user") {
            self.user = None;
        }
        if !fields.contains(&"target") {
            self.target = None;
        }
        if !fields.contains(&"role") {
            self.role = None;
        }
        if !fields.contains(&"custom_role") {
            self.custom_role = None;
        }
    }
}

impl Record for RoleGrant {
    const ENTITY: &'static str = "role_grant";
    type Patch = RoleGrantPatch;
}

/// The ID of a role grant.
pub type RoleGrantId = Id<RoleGrant>;

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::test_support::test_id;

    const TRUCK: u32 = 10;
    const CAR: u32 = 11;
    const GARAGE: u32 = 50;
    const HANGAR: u32 = 51;

    /// Asset `n` in the Garage.
    fn scope(n: u32) -> AssetScope {
        AssetScope {
            id: test_id(n),
            group: test_id(GARAGE),
        }
    }

    fn grant(target: GrantTarget, role: Role) -> RoleGrant {
        RoleGrant {
            custom: None,
            user: test_id(1),
            target,
            role,
        }
    }

    fn on(asset: u32, role: Role) -> RoleGrant {
        grant(GrantTarget::Asset(test_id(asset)), role)
    }

    fn everywhere(role: Role) -> RoleGrant {
        grant(GrantTarget::AllAssets, role)
    }

    #[test]
    fn the_highest_covering_grant_wins() {
        let grants = [everywhere(Role::Driver), on(TRUCK, Role::Maintainer)];
        assert_eq!(role_on(&grants, scope(TRUCK)), Some(Role::Maintainer));
        assert_eq!(role_on(&grants, scope(CAR)), Some(Role::Driver));
        assert_eq!(role_on(&[on(TRUCK, Role::Admin)], scope(CAR)), None);
    }

    #[test]
    fn maintainers_send_out_and_admins_buy_and_dispose() {
        let maintainer = [on(TRUCK, Role::Maintainer)];
        let admin = [on(TRUCK, Role::Admin)];
        let may = |grants: &[RoleGrant], mode, kind| {
            permits_on_asset(grants, mode, AssetAction::to_log(kind), scope(TRUCK))
        };
        assert!(may(&maintainer, ActiveMode::Maintainer, EventKind::SentOut));
        assert!(may(
            &maintainer,
            ActiveMode::Maintainer,
            EventKind::Returned
        ));
        assert!(!may(
            &maintainer,
            ActiveMode::Maintainer,
            EventKind::Acquired
        ));
        assert!(!may(
            &maintainer,
            ActiveMode::Maintainer,
            EventKind::Disposed
        ));
        assert!(!may(&admin, ActiveMode::Maintainer, EventKind::Disposed));
        assert!(may(&admin, ActiveMode::Admin, EventKind::Disposed));
        assert!(may(&admin, ActiveMode::Admin, EventKind::Acquired));
        assert!(!may(&admin, ActiveMode::Driver, EventKind::SentOut));
    }

    #[test]
    fn all_assets_covers_assets_added_later() {
        let grants = [everywhere(Role::Maintainer)];
        let new_asset = scope(999);
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Maintainer,
            AssetAction::LogMaintenance,
            new_asset
        ));
    }

    #[test]
    fn the_mode_caps_what_a_role_can_do() {
        let grants = [everywhere(Role::Admin)];
        let truck = scope(TRUCK);
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Driver,
            AssetAction::LogFuel,
            truck
        ));
        assert!(!permits_on_asset(
            &grants,
            ActiveMode::Driver,
            AssetAction::LogMaintenance,
            truck
        ));
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Maintainer,
            AssetAction::LogMaintenance,
            truck
        ));
        assert!(!permits_on_asset(
            &grants,
            ActiveMode::Maintainer,
            AssetAction::ManageAsset,
            truck
        ));
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Admin,
            AssetAction::ManageAsset,
            truck
        ));
    }

    #[test]
    fn per_vehicle_roles_still_apply_inside_a_mode() {
        // Maintainer on the truck, Driver on the car: in Maintainer mode, the car stays at Driver.
        let grants = [on(TRUCK, Role::Maintainer), on(CAR, Role::Driver)];
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Maintainer,
            AssetAction::LogMaintenance,
            scope(TRUCK)
        ));
        assert!(!permits_on_asset(
            &grants,
            ActiveMode::Maintainer,
            AssetAction::LogMaintenance,
            scope(CAR)
        ));
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Maintainer,
            AssetAction::LogFuel,
            scope(CAR)
        ));
    }

    #[test]
    fn viewers_can_view_in_any_mode_and_do_nothing_else() {
        let grants = [everywhere(Role::Viewer)];
        let truck = scope(TRUCK);
        assert!(permits_on_asset(
            &grants,
            ActiveMode::Driver,
            AssetAction::View,
            truck
        ));
        assert!(!permits_on_asset(
            &grants,
            ActiveMode::Driver,
            AssetAction::LogFuel,
            truck
        ));
        assert!(
            available_modes(&grants).is_empty(),
            "Viewer-only users work read-only"
        );
    }

    #[test]
    fn available_modes_follow_the_roles_held() {
        assert_eq!(
            available_modes(&[on(TRUCK, Role::Driver)]),
            vec![ActiveMode::Driver]
        );
        assert_eq!(
            available_modes(&[on(TRUCK, Role::Maintainer)]),
            vec![ActiveMode::Driver, ActiveMode::Maintainer]
        );
        // Admin of one vehicle isn't the household's Admin.
        assert_eq!(
            available_modes(&[on(TRUCK, Role::Admin)]),
            vec![ActiveMode::Driver, ActiveMode::Maintainer]
        );
        assert_eq!(
            available_modes(&[everywhere(Role::Admin)]),
            vec![
                ActiveMode::Driver,
                ActiveMode::Maintainer,
                ActiveMode::Admin
            ]
        );
    }

    #[test]
    fn household_actions_need_admin_on_all_assets_in_admin_mode() {
        let admin = [everywhere(Role::Admin)];
        assert!(permits_admin(
            &admin,
            ActiveMode::Admin,
            AdminAction::ManageUsers
        ));
        assert!(!permits_admin(
            &admin,
            ActiveMode::Maintainer,
            AdminAction::ManageUsers
        ));
        assert!(!permits_admin(
            &[on(TRUCK, Role::Admin)],
            ActiveMode::Admin,
            AdminAction::ManageUsers
        ));
    }

    #[test]
    fn there_is_always_an_enabled_admin() {
        let admin_id = test_id(1);
        let other = test_id(2);
        let admin = RoleGrant {
            custom: None,
            user: admin_id,
            target: GrantTarget::AllAssets,
            role: Role::Admin,
        };
        let maintainer = RoleGrant {
            custom: None,
            user: other,
            target: GrantTarget::AllAssets,
            role: Role::Maintainer,
        };

        assert!(leaves_an_admin(&[admin, maintainer], |_| true));
        assert!(
            !leaves_an_admin(&[maintainer], |_| true),
            "removing the last Admin's grant"
        );
        assert!(
            !leaves_an_admin(&[admin, maintainer], |user| user != admin_id),
            "disabling the last Admin"
        );
        let one_vehicle_admin = RoleGrant {
            target: GrantTarget::Asset(test_id(TRUCK)),
            ..admin
        };
        assert!(!leaves_an_admin(&[one_vehicle_admin], |_| true));
    }

    #[test]
    fn a_group_grant_covers_its_assets_and_only_those() {
        let grants = [grant(GrantTarget::Group(test_id(HANGAR)), Role::Maintainer)];
        let in_hangar = AssetScope {
            id: test_id(TRUCK),
            group: test_id(HANGAR),
        };
        assert_eq!(role_on(&grants, in_hangar), Some(Role::Maintainer));
        assert_eq!(
            role_on(&grants, scope(CAR)),
            None,
            "the car is in the Garage"
        );
        let added_later = AssetScope {
            id: test_id(999),
            group: test_id(HANGAR),
        };
        assert_eq!(role_on(&grants, added_later), Some(Role::Maintainer));
    }

    #[test]
    fn a_move_lists_who_gains_loses_and_changes_access() {
        let (sam, alex, pat, jordan) = (test_id(2), test_id(3), test_id(4), test_id(1));
        let grants = [
            // Jordan: Admin everywhere, unchanged by any move.
            RoleGrant {
                custom: None,
                user: jordan,
                target: GrantTarget::AllAssets,
                role: Role::Admin,
            },
            // Sam: Driver in the Garage only, so loses the truck.
            RoleGrant {
                custom: None,
                user: sam,
                target: GrantTarget::Group(test_id(GARAGE)),
                role: Role::Driver,
            },
            // Alex: Maintainer in the Hangar, so gains it.
            RoleGrant {
                custom: None,
                user: alex,
                target: GrantTarget::Group(test_id(HANGAR)),
                role: Role::Maintainer,
            },
            // Pat: Viewer everywhere, Maintainer on the truck itself: unchanged.
            RoleGrant {
                custom: None,
                user: pat,
                target: GrantTarget::AllAssets,
                role: Role::Viewer,
            },
            RoleGrant {
                custom: None,
                user: pat,
                target: GrantTarget::Asset(test_id(TRUCK)),
                role: Role::Maintainer,
            },
        ];
        let changes = access_change(&grants, test_id(TRUCK), test_id(GARAGE), test_id(HANGAR));
        assert_eq!(
            changes,
            vec![
                AccessChange {
                    user: sam,
                    before: Some(Role::Driver),
                    after: None
                },
                AccessChange {
                    user: alex,
                    before: None,
                    after: Some(Role::Maintainer)
                },
            ]
        );
        assert!(
            access_change(&grants, test_id(TRUCK), test_id(GARAGE), test_id(GARAGE)).is_empty()
        );
    }

    #[test]
    fn grants_round_trip_through_json() {
        let grant = on(TRUCK, Role::Maintainer);
        let json = serde_json::to_string(&grant).unwrap();
        assert!(
            json.contains(r#""kind":"asset""#) && json.contains(r#""role":"maintainer""#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<RoleGrant>(&json).unwrap(), grant);
        let all = serde_json::to_string(&GrantTarget::AllAssets).unwrap();
        assert_eq!(all, r#"{"kind":"all-assets"}"#);
        let group = GrantTarget::Group(test_id(GARAGE));
        let json = serde_json::to_string(&group).unwrap();
        assert!(json.starts_with(r#"{"kind":"group","asset":"#), "{json}");
        assert_eq!(serde_json::from_str::<GrantTarget>(&json).unwrap(), group);
    }

    // --- Properties ------------------------------------------------------------------

    fn role() -> impl Strategy<Value = Role> {
        prop_oneof![
            Just(Role::Viewer),
            Just(Role::Driver),
            Just(Role::Maintainer),
            Just(Role::Admin)
        ]
    }

    fn mode() -> impl Strategy<Value = ActiveMode> {
        prop_oneof![
            Just(ActiveMode::Driver),
            Just(ActiveMode::Maintainer),
            Just(ActiveMode::Admin)
        ]
    }

    fn action() -> impl Strategy<Value = AssetAction> {
        prop_oneof![
            Just(AssetAction::View),
            Just(AssetAction::LogFuel),
            Just(AssetAction::LogReading),
            Just(AssetAction::OpenSquawk),
            Just(AssetAction::LogMaintenance),
            Just(AssetAction::DispositionSquawk),
            Just(AssetAction::ConfigureMaintenance),
            Just(AssetAction::ManageAsset),
            Just(AssetAction::SendOut),
            Just(AssetAction::RecordOwnership),
        ]
    }

    /// A grant on all assets, on one of three assets, or on one of two groups.
    fn any_grant() -> impl Strategy<Value = RoleGrant> {
        (0..6_u32, role()).prop_map(|(target, role)| match target {
            0 => everywhere(role),
            1..=3 => on(TRUCK + target - 1, role),
            _ => grant(GrantTarget::Group(test_id(GARAGE + target - 4)), role),
        })
    }

    proptest! {
        #[test]
        fn more_grants_never_take_a_permission_away(
            grants in prop::collection::vec(any_grant(), 0..6),
            extra in any_grant(),
            mode in mode(),
            action in action(),
            asset in 0..3_u32,
        ) {
            let asset = scope(TRUCK + asset);
            let before = permits_on_asset(&grants, mode, action, asset);
            let mut more = grants;
            more.push(extra);
            prop_assert!(!before || permits_on_asset(&more, mode, action, asset));
        }

        #[test]
        fn a_move_changes_nothing_for_grants_on_all_assets_or_the_asset_itself(
            role in role(),
            on_the_asset in any::<bool>(),
        ) {
            let target = if on_the_asset { GrantTarget::Asset(test_id(TRUCK)) } else { GrantTarget::AllAssets };
            let grants = [grant(target, role)];
            prop_assert!(access_change(&grants, test_id(TRUCK), test_id(GARAGE), test_id(HANGAR)).is_empty());
        }

        #[test]
        fn the_preview_matches_the_check_after_the_move(
            grants in prop::collection::vec(any_grant(), 0..6),
        ) {
            let changes = access_change(&grants, test_id(TRUCK), test_id(GARAGE), test_id(HANGAR));
            let moved = AssetScope { id: test_id(TRUCK), group: test_id(HANGAR) };
            for change in changes {
                prop_assert_eq!(change.after, role_on(&grants, moved));
            }
        }

        #[test]
        fn a_higher_mode_never_takes_a_permission_away(
            grants in prop::collection::vec(any_grant(), 0..6),
            action in action(),
            asset in 0..3_u32,
        ) {
            let asset = scope(TRUCK + asset);
            let driver = permits_on_asset(&grants, ActiveMode::Driver, action, asset);
            let maintainer = permits_on_asset(&grants, ActiveMode::Maintainer, action, asset);
            let admin = permits_on_asset(&grants, ActiveMode::Admin, action, asset);
            prop_assert!(!driver || maintainer);
            prop_assert!(!maintainer || admin);
        }

        #[test]
        fn driver_mode_never_does_maintainer_work(
            grants in prop::collection::vec(any_grant(), 0..6),
            action in action(),
            asset in 0..3_u32,
        ) {
            if action.required_role() >= Role::Maintainer {
                prop_assert!(!permits_on_asset(&grants, ActiveMode::Driver, action, scope(TRUCK + asset)));
            }
        }
    }
}
