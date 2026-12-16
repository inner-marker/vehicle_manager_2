//! The client ↔ server API contract: version, headers, handshake, and refusal reasons.
//!
//! The **API version** is separate from the app version (plan §8): it changes only
//! when the contract between app and server changes. Every request to a path under
//! [`API_PATH_PREFIX`] carries the client's API version in [`API_VERSION_HEADER`]
//! and is made by a signed-in session: the session cookie (web) or `Authorization: Bearer
//! <session token>` (desktop).
//! The server checks both before any server function runs (phaseplan-1.md step 7).
//!
//! # Examples
//!
//! ```
//! use domain::api::{API_VERSION, ApiError, check_client_api_version};
//!
//! assert_eq!(check_client_api_version(API_VERSION), Ok(()));
//! assert_eq!(check_client_api_version(API_VERSION + 1), Err(ApiError::ClientTooNew));
//! ```

use serde::{Deserialize, Serialize};

use crate::i18n::{MessageId, messages};

/// The API version this build speaks. 2 (phaseplan-3.md 2c, #073): a desktop pairs at sign-in
/// and signs its requests. 3 (phaseplan-6.md 3b, #090): a desktop sends pinned vehicles
/// (`SetGaragePins`) with its offline changes. 4 (phaseplan-6.md 4c, #091): grants may name a
/// household's custom role, whose permissions a desktop checks offline.
pub const API_VERSION: u32 = 4;

/// The oldest client API version this build's server still accepts: the one before (#072).
/// A version-3 desktop sends nothing new; it's stopped by the schema check (migration 0034)
/// before it could misread a custom role's grant.
pub const MIN_SUPPORTED_API_VERSION: u32 = 3;

/// Header carrying the client's API version (a plain integer, e.g. `1`).
pub const API_VERSION_HEADER: &str = "x-api-version";

/// Every server function lives under this path, and the auth layer guards all of it.
pub const API_PATH_PREFIX: &str = "/api/";

/// Why the server refused a request. Sent as a kebab-case string (e.g.
/// `"invalid-credential"`) so the client can show a translated message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApiError {
    /// No session was sent: not signed in.
    MissingCredential,
    /// A session was sent but isn't valid (ended, signed out, or unknown).
    InvalidCredential,
    /// The server can't check sessions (its database isn't open), so it refuses (fail closed).
    AuthNotConfigured,
    /// No API version header.
    MissingApiVersion,
    /// The API version header isn't a whole number.
    MalformedApiVersion,
    /// The client's API version is older than the server still supports: update the app.
    ClientTooOld,
    /// The client's API version is newer than the server's: update the server first.
    ClientTooNew,
    /// A paired device's request had no valid signature (missing, out of time, reused, or not
    /// its key; phaseplan-3.md 2b, #073).
    DeviceSignature,
    /// Too many requests from this client or account (phaseplan-6.md 4f): try again after the
    /// response's `Retry-After` seconds.
    TooManyRequests,
}

impl ApiError {
    /// Every reason, for exhaustive tests and the UI.
    pub const ALL: [Self; 9] = [
        Self::MissingCredential,
        Self::InvalidCredential,
        Self::AuthNotConfigured,
        Self::MissingApiVersion,
        Self::MalformedApiVersion,
        Self::ClientTooOld,
        Self::ClientTooNew,
        Self::DeviceSignature,
        Self::TooManyRequests,
    ];

    /// The HTTP status the server responds with.
    pub const fn http_status(self) -> u16 {
        match self {
            Self::MissingCredential | Self::InvalidCredential | Self::DeviceSignature => 401,
            Self::AuthNotConfigured => 503,
            Self::MissingApiVersion | Self::MalformedApiVersion | Self::ClientTooNew => 400,
            // 426 Upgrade Required: the client must update to talk to this server.
            Self::ClientTooOld => 426,
            Self::TooManyRequests => 429,
        }
    }

    /// The user-facing explanation, through the translation layer.
    pub const fn message(self) -> MessageId {
        match self {
            Self::MissingCredential => messages::API_ERROR_MISSING_CREDENTIAL,
            Self::InvalidCredential => messages::API_ERROR_INVALID_CREDENTIAL,
            Self::AuthNotConfigured => messages::API_ERROR_AUTH_NOT_CONFIGURED,
            Self::MissingApiVersion => messages::API_ERROR_MISSING_API_VERSION,
            Self::MalformedApiVersion => messages::API_ERROR_MALFORMED_API_VERSION,
            Self::ClientTooOld => messages::API_ERROR_CLIENT_TOO_OLD,
            Self::ClientTooNew => messages::API_ERROR_CLIENT_TOO_NEW,
            Self::DeviceSignature => messages::API_ERROR_DEVICE_SIGNATURE,
            Self::TooManyRequests => messages::API_ERROR_TOO_MANY_REQUESTS,
        }
    }

    /// Whether this is a sign-in problem (as opposed to a version problem).
    pub const fn is_auth_failure(self) -> bool {
        matches!(
            self,
            Self::MissingCredential
                | Self::InvalidCredential
                | Self::AuthNotConfigured
                | Self::DeviceSignature
        )
    }

    /// A short English description for logs and the response's `message` field.
    /// Never shown in the UI, which uses [`ApiError::message`].
    pub const fn description(self) -> &'static str {
        match self {
            Self::MissingCredential => "not signed in",
            Self::InvalidCredential => "session not valid",
            Self::AuthNotConfigured => "server can't check sessions",
            Self::MissingApiVersion => "missing API version header",
            Self::MalformedApiVersion => "malformed API version header",
            Self::ClientTooOld => "client API version is too old",
            Self::ClientTooNew => "client API version is newer than the server",
            Self::DeviceSignature => "device signature missing or not valid",
            Self::TooManyRequests => "too many requests",
        }
    }
}

/// Whether a client speaking `client_version` may talk to this server.
///
/// # Errors
///
/// [`ApiError::ClientTooOld`] below [`MIN_SUPPORTED_API_VERSION`];
/// [`ApiError::ClientTooNew`] above [`API_VERSION`] (the server must be upgraded first).
pub const fn check_client_api_version(client_version: u32) -> Result<(), ApiError> {
    if client_version < MIN_SUPPORTED_API_VERSION {
        Err(ApiError::ClientTooOld)
    } else if client_version > API_VERSION {
        Err(ApiError::ClientTooNew)
    } else {
        Ok(())
    }
}

/// Parses the [`API_VERSION_HEADER`] value.
///
/// # Errors
///
/// [`ApiError::MalformedApiVersion`] if it isn't a whole, non-negative number.
pub fn parse_api_version(header_value: &str) -> Result<u32, ApiError> {
    header_value
        .trim()
        .parse()
        .map_err(|_| ApiError::MalformedApiVersion)
}

/// What the server reports about itself in the handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handshake {
    /// The server's app version (e.g. `0.1.0`).
    pub app_version: String,
    /// The API version the server speaks.
    pub api_version: u32,
    /// The oldest client API version the server accepts.
    pub min_supported_api_version: u32,
    /// The server's clock, as Unix epoch milliseconds (UTC).
    pub server_time_ms: i64,
    /// Whether the server's database is open and passed its last check. An unhealthy
    /// server refuses changes. Missing from servers before Phase 2, which counts as healthy.
    #[serde(default = "healthy_by_default")]
    pub healthy: bool,
    /// The server's exact build (phaseplan-3.md 1c). Missing from older servers, which reads as
    /// unknown.
    #[serde(default)]
    pub build: crate::build_info::BuildInfo,
    /// The server's database ID (phaseplan-3.md 2d): the same server even at a new address. Missing
    /// from older servers.
    #[serde(default)]
    pub database_id: Option<String>,
}

/// Who is signed in, as the client sees it (from the session check and sign-in).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    /// Their username.
    pub username: crate::user::Username,
    /// Their display name.
    pub display_name: String,
    /// They must choose a new password before anything else.
    pub must_change_password: bool,
    /// The mode the session is in.
    pub mode: crate::access::ActiveMode,
    /// The modes they may switch to (empty for a Viewer-only user, who works read-only).
    pub available_modes: Vec<crate::access::ActiveMode>,
    /// The server's timer lengths (normal, or test timers on a test build; #054), so every
    /// device times out the same way.
    #[serde(default)]
    pub timers: crate::timers::Timers,
}

/// The session check's answer: who is signed in (if anyone), and whether the server still
/// needs its first Admin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionState {
    /// The signed-in user, or `None`.
    pub signed_in: Option<SessionInfo>,
    /// No users exist yet: the app should offer first-Admin setup instead of sign-in.
    pub setup_needed: bool,
    /// The server's instance name, e.g. `test` (decision #062); `None` on the main server, and
    /// from servers before it existed.
    #[serde(default)]
    pub instance: Option<String>,
    /// The server sends password reset links by email (phaseplan-6.md 4h), so **Forgot your
    /// password?** asks for a username or email address. Missing from older servers.
    #[serde(default)]
    pub email_reset: bool,
}

/// What a desktop sends with its sign-in to pair (phaseplan-3.md 2c, #073): its public key and a
/// name. Browsers send none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pairing {
    /// The device's Ed25519 public key, as 64 hex characters.
    pub public_key: String,
    /// The device's name (the computer's name), if it has one; tidied by the server.
    pub name: Option<String>,
}

/// The answer to a first-Admin setup attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum SetupOutcome {
    /// The Admin was created and is signed in (as for [`SignInOutcome::SignedIn`]).
    SignedIn {
        /// The new Admin.
        session: SessionInfo,
        /// The session token, if asked for (the desktop app).
        token: Option<crate::secret::Secret>,
    },
    /// The setup code is wrong.
    WrongCode,
    /// Too many wrong codes; try again after this many seconds.
    TooManyAttempts {
        /// How long to wait.
        retry_after_seconds: i64,
    },
    /// The username breaks a rule.
    InvalidUsername {
        /// Which rule.
        reason: crate::user::UsernameError,
    },
    /// The display name breaks a rule.
    InvalidDisplayName {
        /// Which rule.
        reason: crate::user::DisplayNameError,
    },
    /// The password breaks a rule.
    InvalidPassword {
        /// Which rule.
        reason: crate::user::PasswordError,
    },
    /// An Admin already exists: sign in instead.
    AlreadySetUp,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer to setup step 1, checking the setup code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum CheckSetupCodeOutcome {
    /// The code is right: go on to step 2.
    Valid,
    /// The code is wrong.
    WrongCode,
    /// Too many wrong codes; try again after this many seconds.
    TooManyAttempts {
        /// How long to wait.
        retry_after_seconds: i64,
    },
    /// An Admin already exists: sign in instead.
    AlreadySetUp,
}

/// Whether a user can sign in, and with what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountStatus {
    /// Signs in with their own password.
    Active,
    /// Has a temporary password they must change at their next sign-in.
    TemporaryPassword,
    /// Can't sign in.
    Disabled,
}

/// One user, as the Users screen (Admin mode) shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSummary {
    /// The user's ID.
    pub id: crate::user::UserId,
    /// Their username.
    pub username: crate::user::Username,
    /// Their display name.
    pub display_name: String,
    /// Whether they can sign in, and with what.
    pub status: AccountStatus,
    /// Their role on all vehicles, if any.
    pub role_on_all: Option<crate::access::Role>,
    /// Every role they have: on all vehicles, a group, or one vehicle (#058), the highest
    /// for each, in that order.
    pub roles: Vec<(crate::access::GrantTarget, crate::access::Role)>,
    /// Where they hold one of the household's custom roles (#091), and which; there `roles`
    /// says Viewer.
    #[serde(default)]
    pub custom_roles: Vec<(crate::access::GrantTarget, crate::custom_role::CustomRoleId)>,
    /// This is the signed-in Admin.
    pub is_you: bool,
    /// They're the last enabled Admin: they can't be disabled or lose the Admin role.
    pub is_last_admin: bool,
    /// How many devices they're signed in on (phaseplan-3.md 2e).
    #[serde(default)]
    pub devices: u32,
    /// Their email address, if they have one (phaseplan-6.md 4h). Missing from older servers.
    #[serde(default)]
    pub email: Option<String>,
}

/// A device someone is signed in on, for Settings → Devices and the Admin's view of a person's
/// devices (phaseplan-3.md 2e, #073).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceView {
    /// Its ID.
    pub id: crate::id::DeviceId,
    /// Desktop or browser.
    pub kind: crate::device::DeviceKind,
    /// Its name, if it has one.
    pub name: Option<crate::device::DeviceName>,
    /// Whether it's a desktop paired with its own key (a desktop without one is an older
    /// version of the app).
    pub paired: bool,
    /// When it was added (its first sign-in).
    pub added_at: crate::time::UnixMillis,
    /// When it was last used.
    pub last_seen: crate::time::UnixMillis,
    /// It's the device this request came from.
    pub this_device: bool,
}

/// The answer to a Devices request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum DevicesOutcome {
    /// The devices, most recently used first.
    Devices {
        /// Each signed-in device.
        devices: Vec<DeviceView>,
    },
    /// Done.
    Done,
    /// Not signed in.
    NotSignedIn,
    /// Not allowed: someone else's device, or another person's devices outside Admin mode.
    NotAllowed,
    /// There's no such device (or it's already signed out).
    NotFound,
    /// The new name breaks a rule.
    InvalidName {
        /// Which rule.
        reason: crate::device::DeviceNameError,
    },
    /// The server can't do it now (see its log).
    Unavailable,
}

/// The answer to a Users screen request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum UserAdminOutcome {
    /// The household's users, by username.
    Users {
        /// Everyone (not deleted).
        users: Vec<UserSummary>,
    },
    /// Done.
    Done,
    /// Done; give this temporary password to the user. Shown once.
    TemporaryPassword {
        /// The password, e.g. `QX7M-K2PD-9WRT`, typed exactly as shown.
        password: crate::secret::Secret,
    },
    /// Not in Admin mode, or not the household's Admin.
    NotAllowed,
    /// It would leave the household without an enabled Admin.
    LastAdmin,
    /// Someone already has that username.
    UsernameTaken,
    /// The username breaks a rule.
    InvalidUsername {
        /// Which rule.
        reason: crate::user::UsernameError,
    },
    /// The display name breaks a rule.
    InvalidDisplayName {
        /// Which rule.
        reason: crate::user::DisplayNameError,
    },
    /// There's no such user.
    NotFound,
    /// The server couldn't do it right now.
    Unavailable,
    /// A "Create your password" link was emailed to the new person (phaseplan-6.md 4i, #072).
    LinkSent {
        /// Where.
        address: String,
    },
    /// The email address breaks a rule, or someone else has it.
    InvalidEmail {
        /// Why.
        reason: crate::email::EmailError,
    },
    /// The link couldn't be sent: email is off, or the mail server refused (the server's log
    /// says).
    LinkNotSent,
}

/// The answer to completing a password recovery (decision #047).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum RecoveryOutcome {
    /// The new password is set; signed in (as for [`SignInOutcome::SignedIn`]).
    SignedIn {
        /// Who signed in.
        session: SessionInfo,
        /// The session token, if asked for (the desktop app).
        token: Option<crate::secret::Secret>,
    },
    /// The code is wrong, used, or expired.
    WrongCode,
    /// Too many attempts; try again after this many seconds.
    TooManyAttempts {
        /// How long to wait.
        retry_after_seconds: i64,
    },
    /// The new password breaks a rule.
    InvalidPassword {
        /// Which rule.
        reason: crate::user::PasswordError,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// Someone's display preferences, as the Settings screen shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferencesView {
    /// What they chose themselves (unchosen settings follow the household).
    pub mine: crate::preferences::PreferenceChoices,
    /// What the household chose (unchosen settings follow the built-in defaults).
    pub household: crate::preferences::PreferenceChoices,
    /// What's in effect for them.
    pub effective: crate::preferences::Preferences,
}

/// The answer to a Settings request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum PreferencesOutcome {
    /// The preferences (after any change).
    Preferences {
        /// Mine, the household's, and the effective ones.
        view: PreferencesView,
    },
    /// Household defaults need the household's Admin in Admin mode.
    NotAllowed,
    /// Due warnings that don't make sense (a step earlier than the one before it, or past
    /// 100% or the most days).
    BadDueWarnings,
    /// The server couldn't do it right now.
    Unavailable,
}

/// A group in the Garage, with how many of its vehicles the person can see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupSummary {
    /// Its ID.
    pub id: crate::group::GroupId,
    /// Its name and icon.
    pub group: crate::group::Group,
    /// How many of its vehicles the person can see.
    pub vehicles: usize,
}

/// A vehicle the person can see, with their role on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetSummary {
    /// Its ID.
    pub id: crate::asset::AssetId,
    /// Its details.
    pub asset: crate::asset::Asset,
    /// The person's role on it.
    pub role: crate::access::Role,
    /// Its current license plate, as shown ("NC · NCX 4471"), if it has one.
    #[serde(default)]
    pub plate: Option<String>,
    /// What its lifecycle events say about it now: the status it shows (from them where they
    /// say, out for service or disposed; otherwise what Setup says, `asset.status`), and more
    /// (milestone 9, #067).
    #[serde(default)]
    pub standing: crate::lifecycle::Standing,
    /// Its most urgent due step, if anything on it comes due (Phase 5, #082).
    #[serde(default)]
    pub due: Option<crate::due::DueStep>,
    /// Its default usage's readiness: the usage's name and the answer (#086).
    #[serde(default)]
    pub ready: Option<(crate::label::Label, crate::readiness::Mark)>,
    /// Its household vehicle type's name and icon, unless it has none or it's been removed
    /// (#090).
    #[serde(default)]
    pub vehicle_type: Option<crate::vehicle_type::TypeLabel>,
    /// What the person's grants allow on it, whatever the mode (built-in and custom roles,
    /// #091); screens show what the mode allows of it.
    #[serde(default)]
    pub permissions: crate::access::Permissions,
}

/// The Garage: the groups and vehicles the person can see, and what they may do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GarageView {
    /// Groups with at least one visible vehicle (every group, for the household's Admin), by
    /// name.
    pub groups: Vec<GroupSummary>,
    /// The vehicles they can see, archived ones included, by name.
    pub assets: Vec<AssetSummary>,
    /// They may add vehicles (the household's Admin, in Admin mode).
    pub can_add: bool,
    /// They may manage groups and move vehicles (the household's Admin, in Admin mode).
    pub can_manage_groups: bool,
    /// How they sort the Garage (#056).
    pub sort: crate::preferences::GarageSort,
    /// Their custom order, for the Custom sort.
    pub order: Vec<crate::asset::AssetId>,
    /// The vehicles they've pinned (#090): first in their own group, whatever the sort.
    #[serde(default)]
    pub pinned: Vec<crate::asset::AssetId>,
    /// The fleet strip's counts, over the vehicles the Garage shows (#083).
    #[serde(default)]
    pub fleet: crate::due::FleetCounts,
}

/// What a person may do on a vehicle, from what the server sent: its `permissions`, or, from a
/// server older than custom roles (which sends none), everything their built-in `role` allows.
#[must_use]
pub fn vehicle_permissions(
    permissions: crate::access::Permissions,
    role: crate::access::Role,
) -> crate::access::Permissions {
    if permissions == crate::access::Permissions::NONE {
        crate::access::Permissions::of_role(role)
    } else {
        permissions
    }
}

impl AssetSummary {
    /// What the person may do on it, whatever the mode.
    #[must_use]
    pub fn allowed(&self) -> crate::access::Permissions {
        vehicle_permissions(self.permissions, self.role)
    }

    /// Whether the person may do `action` on it in `mode` (#069, #091).
    #[must_use]
    pub fn may(&self, mode: crate::access::ActiveMode, action: crate::access::AssetAction) -> bool {
        self.allowed().allows(mode, action)
    }
}

impl AssetView {
    /// What the person may do on it, whatever the mode.
    #[must_use]
    pub fn allowed(&self) -> crate::access::Permissions {
        vehicle_permissions(self.permissions, self.role)
    }

    /// Whether the person may do `action` on it in `mode` (#069, #091).
    #[must_use]
    pub fn may(&self, mode: crate::access::ActiveMode, action: crate::access::AssetAction) -> bool {
        self.allowed().allows(mode, action)
    }
}

/// One vehicle's page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetView {
    /// Its ID.
    pub id: crate::asset::AssetId,
    /// Its details.
    pub asset: crate::asset::Asset,
    /// The person's role on it.
    pub role: crate::access::Role,
    /// They may edit, archive, or delete it now (Admin role on it, in Admin mode).
    pub can_manage: bool,
    /// They may change its meters and custom fields now (Maintainer role, in Maintainer or
    /// Admin mode).
    pub can_configure: bool,
    /// They may move it to another group (the household's Admin, in Admin mode).
    pub can_move: bool,
    /// Its meters.
    pub meters: Vec<(crate::meter::MeterId, crate::meter::Meter)>,
    /// Its custom field definitions.
    pub fields: Vec<(
        crate::custom_field::CustomFieldId,
        crate::custom_field::CustomField,
    )>,
    /// Its current license plate, as shown ("NC · NCX 4471"), if it has one.
    #[serde(default)]
    pub plate: Option<String>,
    /// What its lifecycle events say about it now (milestone 9, #067).
    #[serde(default)]
    pub standing: crate::lifecycle::Standing,
    /// Its household vehicle type's name and icon (#090), as on [`AssetSummary`].
    #[serde(default)]
    pub vehicle_type: Option<crate::vehicle_type::TypeLabel>,
    /// What the person's grants allow on it, as on [`AssetSummary`] (#091).
    #[serde(default)]
    pub permissions: crate::access::Permissions,
}

/// How one person's access changes in a move, for the preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveChange {
    /// Who.
    pub user: crate::user::UserId,
    /// Their display name.
    pub display_name: String,
    /// Their role on the vehicle now (`None`: no access).
    pub before: Option<crate::access::Role>,
    /// Their role on it after the move.
    pub after: Option<crate::access::Role>,
}

/// What the geocoder suggests for a point (decisions #038, #059).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceSuggestion {
    /// The city, state or province, and country.
    pub place: crate::location::Place,
    /// The country's name, e.g. "United States of America".
    pub country_name: String,
    /// The nearest city's time zone, if known.
    pub time_zone: Option<crate::location::TimeZone>,
    /// The point is inside the country's boundary (false: the nearest country, e.g. offshore).
    pub inside_country: bool,
    /// The data version it came from (stored with a derived place, plan §3).
    pub data_version: String,
    /// Up to five places nearby, nearest first, to choose the city from (#061).
    pub nearby: Vec<crate::location::NearbyPlace>,
}

/// What's known about a point: the person's saved place it's in, and the suggested place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Located {
    /// The person's nearest saved place whose radius contains the point, if any.
    pub saved: Option<(crate::location::SavedPlaceId, crate::location::SavedPlace)>,
    /// The geocoder's suggestion; `None` while place lookup is unavailable.
    pub suggestion: Option<PlaceSuggestion>,
}

/// About the place data, for About on Diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceDataInfo {
    /// The data's version, e.g. `2026-11-02`.
    pub data_version: String,
    /// The credit to show (GeoNames and Natural Earth).
    pub attribution: String,
}

/// The answer to a saved places or place lookup request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum PlacesOutcome {
    /// The person's saved places, by name.
    Places {
        /// Each place and its ID.
        places: Vec<(crate::location::SavedPlaceId, crate::location::SavedPlace)>,
    },
    /// What's known about a point.
    Located {
        /// The saved place and suggestion (boxed: much larger than the other answers).
        located: Box<Located>,
    },
    /// Every country, by name, for typing a place by hand.
    Countries {
        /// Each country's code and name.
        countries: Vec<(crate::location::CountryCode, String)>,
    },
    /// About the place data (`None` while it's unavailable).
    DataInfo {
        /// Its version and credit.
        info: Option<PlaceDataInfo>,
    },
    /// A saved place was added.
    Added {
        /// Its ID.
        id: crate::location::SavedPlaceId,
    },
    /// Done.
    Done,
    /// No such saved place of this person's.
    NotFound,
    /// The form was refused.
    Invalid {
        /// Why.
        problem: crate::location::LocationError,
    },
    /// The server couldn't do it (no database, or a storage error).
    Unavailable,
}

/// The answer to a Garage, vehicle, or group request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum AssetsOutcome {
    /// The Garage.
    Garage {
        /// What the person can see (boxed: it's far the largest outcome).
        view: Box<GarageView>,
    },
    /// One vehicle.
    Asset {
        /// Its page.
        view: Box<AssetView>,
    },
    /// A vehicle was added.
    Added {
        /// Its ID.
        id: crate::asset::AssetId,
        /// Its type's template's meter rules left out, as "requirement: meter" (no matching
        /// meter; #090).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<(crate::label::Label, crate::label::Label)>,
    },
    /// Who gains, loses, or changes access if the vehicle moves.
    MovePreview {
        /// The people affected (empty: nobody).
        changes: Vec<MoveChange>,
    },
    /// Done.
    Done,
    /// There's no such vehicle, meter, field, or group (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The form was refused.
    Invalid {
        /// Why.
        problem: crate::asset_form::Problem,
    },
    /// A calculated field's or derived meter's formula was refused (#087).
    InvalidFormula {
        /// Why.
        problem: crate::formula::FormulaError,
    },
    /// A formula uses this field or meter, so it can't be removed, turned off, or changed
    /// that way.
    InUse {
        /// The calculated field's or derived meter's name.
        by: String,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// A calculated field's value on an event (#087), or why it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalculatedValue {
    /// Which field.
    pub field: crate::custom_field::CustomFieldId,
    /// Its value, rounded as the person sees it, or why there's none.
    pub value: Result<crate::formula::Quantity, crate::formula::NoValue>,
}

/// One kind of event's earlier values on a vehicle, for working calculated fields out on the
/// log form as values are typed (#087).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaHistory {
    /// Which kind.
    pub kind: crate::meter::EventKind,
    /// Its events' values, oldest first.
    pub earlier: Vec<crate::formula::Scope>,
}

/// One event as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventView {
    /// Its ID.
    pub id: crate::event::EventId,
    /// The event.
    pub event: crate::event::Event,
    /// The event that corrects it, if any (then the correction's values count).
    pub corrected_by: Option<crate::event::EventId>,
    /// The person may edit it or **Finalize now** (a draft they may manage).
    pub may_change: bool,
    /// The person may correct it (finalized, not yet corrected, and they may manage it).
    pub may_correct: bool,
    /// Who logged it, by their display name.
    pub logged_by_name: String,
    /// Who finalized it, by their display name (`None`: not yet, or the server did).
    pub finalized_by_name: Option<String>,
    /// Its calculated fields' values (#087).
    #[serde(default)]
    pub calculated: Vec<CalculatedValue>,
}

/// A meter's latest reading that counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestReading {
    /// Which meter.
    pub meter: crate::meter::MeterId,
    /// When (the event's start).
    pub at: crate::time::UnixMillis,
    /// The value, in the meter's stored unit.
    pub value: i64,
}

/// The answer to an events request (milestone 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum EventsOutcome {
    /// One vehicle's events, newest first.
    Events {
        /// Each event.
        events: Vec<EventView>,
    },
    /// One event.
    Event {
        /// It (boxed: much larger than the other answers).
        view: Box<EventView>,
    },
    /// What the log form needs beyond the vehicle's page.
    LogContext {
        /// Each meter's latest reading.
        latest: Vec<LatestReading>,
        /// The person may keep a reading that doesn't fit, with a reason (the Admin, in Admin
        /// mode).
        may_override_readings: bool,
        /// Earlier events' values, for each kind with a calculated field (#087).
        #[serde(default)]
        history: Vec<FormulaHistory>,
    },
    /// An event was saved (added, edited, or a correction made).
    Saved {
        /// Its ID.
        id: crate::event::EventId,
        /// What's worth telling the person (it was saved anyway).
        warnings: Vec<crate::event_check::Warning>,
    },
    /// Done.
    Done,
    /// There's no such vehicle or event (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The event was refused.
    Invalid {
        /// Why.
        problem: crate::event::EventProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// What opening or changing a squawk sends (milestone 7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SquawkInput {
    /// Which vehicle (fixed once opened).
    pub asset: crate::asset::AssetId,
    /// What's wrong.
    pub description: crate::squawk::SquawkText,
    /// More detail.
    pub notes: crate::notes::Notes,
    /// How serious it is.
    pub severity: crate::squawk::Severity,
    /// When it was noticed.
    pub opened_at: crate::time::UnixMillis,
    /// The event it was found on, if any (fixed once opened).
    pub found_on: Option<crate::event::EventId>,
}

impl SquawkInput {
    /// The fields of `current` this input changes, and only those (#043): its description,
    /// notes, severity, and when it was noticed. Its vehicle and the event it was found on
    /// stay as they were.
    #[must_use]
    pub fn changes_from(self, current: &crate::squawk::Squawk) -> crate::squawk::SquawkPatch {
        crate::squawk::SquawkPatch {
            description: (current.description != self.description).then_some(self.description),
            notes: (current.notes != self.notes).then_some(self.notes),
            severity: (current.severity != self.severity).then_some(self.severity),
            opened_at: (current.opened_at != self.opened_at).then_some(self.opened_at),
            ..crate::squawk::SquawkPatch::default()
        }
    }
}

/// One squawk as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SquawkView {
    /// Its ID.
    pub id: crate::squawk::SquawkId,
    /// The squawk, as opened (and edited).
    pub squawk: crate::squawk::Squawk,
    /// Where it stands now.
    pub status: crate::squawk::SquawkStatus,
    /// Its severity now (the latest disposition's change, or as opened).
    pub severity: crate::squawk::Severity,
    /// Its dispositions that count, oldest first.
    pub history: Vec<crate::squawk::CountedDisposition>,
    /// Who opened it, by their display name.
    pub opened_by_name: String,
    /// The person may change or remove it (it's still open, no job has dealt with it, and
    /// they opened it or are a Maintainer).
    pub may_change: bool,
}

/// The answer to a squawk request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum SquawksOutcome {
    /// One vehicle's squawks, newest first.
    Squawks {
        /// Each squawk.
        squawks: Vec<SquawkView>,
        /// The person may open one on this vehicle (a Driver or higher, in that mode).
        may_open: bool,
    },
    /// One squawk.
    Squawk {
        /// It.
        view: Box<SquawkView>,
    },
    /// A squawk was opened or changed.
    Saved {
        /// Its ID.
        id: crate::squawk::SquawkId,
    },
    /// Done.
    Done,
    /// There's no such vehicle, squawk, or event (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The squawk was refused.
    Invalid {
        /// Why.
        problem: crate::squawk::SquawkProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

// --- Attachments (milestone 8) ------------------------------------------------------------

/// The path files are uploaded to (a plain route, not a server function: its body limit is
/// raised to fit a PDF, #037). The body is the file; the query says what it's for.
pub const UPLOAD_PATH: &str = "/api/v1/files/upload";

/// What an upload is for, as its query (`?for=photo&size=medium`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "for", rename_all = "kebab-case")]
pub enum UploadPurpose {
    /// A photo, kept at `size` (the server converts or shrinks it if needed, #036).
    Photo {
        /// The size picked.
        size: crate::attachment::PhotoSize,
    },
    /// A photo's original, as taken (#036).
    Original,
    /// A photo's metadata as read (EXIF).
    PhotoMetadata,
    /// A PDF (#037).
    Document,
    /// A PDF's first page as a JPEG, which the app draws.
    DocumentThumbnail,
    /// Photos of a document's pages, packed together ([`crate::attachment::pack_pages`]), which
    /// the server prepares like photos at `size` and joins into one PDF (phaseplan-6.md 2c).
    ScannedPages {
        /// The size picked for the pages.
        size: crate::attachment::PhotoSize,
    },
    /// A file a rebuilt server's records name, stored exactly as sent (phaseplan-3.md 7b, #078):
    /// only the household Admin, only right after a rebuild.
    Restore,
}

impl UploadPurpose {
    /// The query string, without the `?`.
    #[must_use]
    pub fn to_query(self) -> String {
        match self {
            Self::Photo { size } => format!("for=photo&size={}", size_query(size)),
            Self::ScannedPages { size } => {
                format!("for=scanned-pages&size={}", size_query(size))
            }
            Self::Original => "for=original".to_owned(),
            Self::PhotoMetadata => "for=photo-metadata".to_owned(),
            Self::Document => "for=document".to_owned(),
            Self::DocumentThumbnail => "for=document-thumbnail".to_owned(),
            Self::Restore => "for=restore".to_owned(),
        }
    }

    /// The purpose from a query string (without the `?`), if it's one.
    #[must_use]
    pub fn from_query(query: &str) -> Option<Self> {
        let value = |key: &str| query_value(query, key);
        let size = || match value("size")? {
            "small" => Some(crate::attachment::PhotoSize::Small),
            "medium" => Some(crate::attachment::PhotoSize::Medium),
            "large" => Some(crate::attachment::PhotoSize::Large),
            _ => None,
        };
        match value("for")? {
            "photo" => Some(Self::Photo { size: size()? }),
            "scanned-pages" => Some(Self::ScannedPages { size: size()? }),
            "original" => Some(Self::Original),
            "photo-metadata" => Some(Self::PhotoMetadata),
            "document" => Some(Self::Document),
            "document-thumbnail" => Some(Self::DocumentThumbnail),
            "restore" => Some(Self::Restore),
            _ => None,
        }
    }
}

/// The value of `key` in a query string (without the `?`), as it's written there.
fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value)
}

/// Where a vehicle's file downloads from (phaseplan-6.md 6c, #093): this, then `/<vehicle id>`,
/// with an [`ExportRequest`] as the query.
pub const EXPORT_VEHICLE_PATH: &str = "/api/v1/export/vehicle";

/// The header a vehicle file's download says how many of its files weren't on the server in.
pub const EXPORT_LEFT_OUT_HEADER: &str = "x-files-left-out";

/// The download path for vehicle `asset`'s file (without its query).
#[must_use]
pub fn export_vehicle_path(asset: crate::asset::AssetId) -> String {
    format!("{EXPORT_VEHICLE_PATH}/{asset}")
}

/// What a vehicle's file is made with, and the device's zone (for the date in its name), as the
/// download's query (`files=1&originals=0&coordinates=0&zone=America/Chicago`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRequest {
    /// What it holds.
    pub options: crate::archive::ExportOptions,
    /// The device's zone.
    pub zone: crate::location::TimeZone,
}

impl ExportRequest {
    /// The query string, without the `?`.
    #[must_use]
    pub fn to_query(&self) -> String {
        let flag = |on: bool| if on { "1" } else { "0" };
        format!(
            "files={}&originals={}&coordinates={}&zone={}",
            flag(self.options.files),
            flag(self.options.originals),
            flag(self.options.coordinates),
            self.zone.as_str()
        )
    }

    /// The request from a query string (without the `?`), if it's one.
    #[must_use]
    pub fn from_query(query: &str) -> Option<Self> {
        let flag = |key: &str| match query_value(query, key)? {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        Some(Self {
            options: crate::archive::ExportOptions {
                files: flag("files")?,
                originals: flag("originals")?,
                coordinates: flag("coordinates")?,
            },
            zone: crate::location::TimeZone::parse(query_value(query, "zone")?).ok()?,
        })
    }
}

/// Where a vehicle's file and a backup download from (the size and time limits' prefix).
pub const EXPORT_PATH_PREFIX: &str = "/api/v1/export/";

/// Where a `.zip` to import is uploaded (phaseplan-6.md 6d, #093): its body is the file,
/// streamed to disk; the answer is an [`ImportOutcome`].
pub const ARCHIVE_UPLOAD_PATH: &str = "/api/v1/archive/upload";

/// An uploaded `.zip` waiting to be imported: its name on the server (32 lowercase hex digits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UploadToken(String);

impl UploadToken {
    /// Its hex digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A token from 16 random bytes.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        Self(
            bytes
                .iter()
                .flat_map(|byte| [HEX[usize::from(byte >> 4)], HEX[usize::from(byte & 0xF)]])
                .map(char::from)
                .collect(),
        )
    }
}

impl TryFrom<String> for UploadToken {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() == 32
            && text
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            Ok(Self(text))
        } else {
            Err("not an upload token")
        }
    }
}

impl From<UploadToken> for String {
    fn from(token: UploadToken) -> Self {
        token.0
    }
}

/// A person in a file to import, and what they're suggested to be here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonInFile {
    /// The person.
    pub person: crate::archive::Person,
    /// The suggestion: the same account, one with their username, or a new one.
    pub suggestion: crate::archive::import::PersonChoice,
}

/// An account here a person in the file may be linked to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountHere {
    /// Its ID.
    pub id: crate::user::UserId,
    /// Its username.
    pub username: crate::user::Username,
    /// Its display name.
    pub display_name: String,
}

/// What a vehicle file holds (step ①).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleInFile {
    /// The vehicle.
    pub asset: crate::asset::Asset,
    /// How many records.
    pub events: usize,
    /// How many squawks.
    pub squawks: usize,
    /// How many photos and documents.
    pub attachments: usize,
    /// How many files the export couldn't put in.
    pub left_out: usize,
}

/// What an uploaded `.zip` holds, and what this server has to import it into (step ①).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveSummary {
    /// The upload, to import or cancel.
    pub upload: UploadToken,
    /// Its manifest.
    pub manifest: crate::archive::Manifest,
    /// In a vehicle file, its vehicle.
    pub vehicle: Option<VehicleInFile>,
    /// The people its records name, with suggestions.
    pub people: Vec<PersonInFile>,
    /// Whether its vehicle is already here (or was, and was deleted): then only as a copy.
    pub already_here: bool,
    /// When this very file was imported here before, if it was (then it's refused).
    pub imported_before: Option<crate::time::UnixMillis>,
    /// The accounts here.
    pub accounts: Vec<AccountHere>,
    /// The groups here, with their names.
    pub groups: Vec<(crate::group::GroupId, String)>,
}

/// Why a file can't be imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportProblem {
    /// It isn't an archive this app makes.
    NotAnArchive,
    /// A newer app made it.
    NewerVersion,
    /// It was changed or damaged.
    Damaged,
    /// It holds something an archive never does (a path elsewhere, a file not matching its
    /// name, more than it says): refused, and nothing was written.
    Unsafe,
    /// It's bigger than an archive may be.
    TooLarge,
    /// A backup, not a vehicle file (restored from Backup, 6e).
    NotAVehicle,
    /// A vehicle file, not a backup (imported from Import a vehicle).
    NotABackup,
    /// Its vehicle is already here: import it as a copy.
    AlreadyHere,
    /// This file was already imported here.
    AlreadyImported,
    /// The upload is gone (cancelled, or a day old): upload it again.
    UploadGone,
    /// The choices don't fit.
    Choices {
        /// Which.
        problem: crate::archive::import::ChoiceProblem,
    },
}

/// The answer to an upload or an import (phaseplan-6.md 6d).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ImportOutcome {
    /// Uploaded and read: what it holds.
    Ready {
        /// What it holds.
        summary: Box<ArchiveSummary>,
    },
    /// Uploaded and read: a backup, and what it holds (phaseplan-6.md 6e).
    BackupReady {
        /// What it holds.
        summary: Box<BackupSummary>,
    },
    /// Imported.
    Imported {
        /// The vehicle, as it's now here.
        asset: crate::asset::AssetId,
        /// The new accounts made.
        people_made: Vec<crate::user::Username>,
        /// Photos and documents left out because their files didn't come.
        left_out: usize,
    },
    /// The upload was cancelled.
    Cancelled,
    /// It can't be imported.
    Refused {
        /// Why.
        problem: ImportProblem,
    },
    /// Only the household's Admin, in Admin mode.
    NotAllowed,
    /// The server couldn't do it right now.
    Unavailable,
}

/// Where a backup is uploaded to restore while setting up a fresh server (phaseplan-6.md 6e):
/// no one is signed in, so the setup code comes in [`SETUP_CODE_HEADER`]. The answer is an
/// [`ImportOutcome`].
pub const ARCHIVE_SETUP_UPLOAD_PATH: &str = "/api/v1/archive/setup-upload";

/// The header carrying the setup code with a backup uploaded while setting up.
pub const SETUP_CODE_HEADER: &str = "x-setup-code";

/// Where a made backup downloads from, by its one-time ticket (phaseplan-6.md 6e): outside
/// `/api/`, so a browser can download it straight to a file (a link can't send the API
/// version header); the ticket is what proves who may.
pub const BACKUP_DOWNLOAD_PATH_PREFIX: &str = "/downloads/backup/";

/// A one-time ticket to download a backup: 32 lowercase hex digits, like an upload's name.
pub type DownloadTicket = UploadToken;

/// The path to download a backup with `ticket`.
#[must_use]
pub fn backup_download_path(ticket: &DownloadTicket) -> String {
    format!("{BACKUP_DOWNLOAD_PATH_PREFIX}{}", ticket.as_str())
}

/// What an uploaded backup holds, and what restoring it would lose here (sketch part 4, ①).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupSummary {
    /// The upload, to restore or cancel.
    pub upload: UploadToken,
    /// Its manifest.
    pub manifest: crate::archive::Manifest,
    /// How many vehicles it holds.
    pub vehicles: usize,
    /// How many records (events).
    pub records: usize,
    /// How many people.
    pub people: usize,
    /// How many photos and documents.
    pub attachments: usize,
    /// What's here now: vehicles.
    pub vehicles_here: usize,
    /// What's here now: records.
    pub records_here: usize,
    /// What restoring it would lose here.
    pub loss: crate::archive::restore::Loss,
}

/// A backup made on the server (phaseplan-6.md 6e).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeBackup {
    /// Its file name, e.g. `household-2026-12-11.zip`.
    pub name: String,
    /// Its size.
    pub bytes: u64,
    /// When it was made.
    pub made: crate::time::UnixMillis,
    /// The ticket to download it with (once).
    pub ticket: DownloadTicket,
    /// Whether it's been downloaded to the end.
    pub downloaded: bool,
}

/// Where making a backup stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum BackupOutcome {
    /// None is being made; the last one, if any, was made then.
    Idle {
        /// When the newest backup on the server was made.
        last: Option<crate::time::UnixMillis>,
        /// When a backup was last downloaded to the end (phaseplan-6.md 7e).
        #[serde(default)]
        downloaded: Option<crate::time::UnixMillis>,
    },
    /// One is being made.
    Making,
    /// Made, and waiting to be downloaded.
    Ready {
        /// The backup.
        backup: MadeBackup,
    },
    /// Making it failed (logged).
    Failed,
    /// Only the household's Admin, in Admin mode.
    NotAllowed,
    /// The server couldn't do it right now.
    Unavailable,
}

/// Why a backup can't be restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum RestoreProblem {
    /// The file can't be read as a backup.
    File {
        /// Why.
        problem: ImportProblem,
    },
    /// The backup of what's here hasn't been made and downloaded yet.
    NotDownloaded,
    /// A sentence wasn't typed as shown.
    Mistyped,
    /// The server isn't fresh any more (someone set it up).
    NotFresh,
}

/// The answer to a step of restoring a backup (phaseplan-6.md 6e).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum RestoreOutcome {
    /// It's started: ask how it's going with the upload's token.
    Started,
    /// It's still going.
    Running,
    /// It's done: every session has ended. The temporary passwords, shown once (everyone
    /// not already here with a password).
    Restored {
        /// The temporary passwords.
        passwords: Vec<crate::sync::TemporaryPassword>,
        /// Photos and documents left out because their files didn't come.
        left_out: usize,
    },
    /// It can't be restored (nothing was changed).
    Refused {
        /// Why.
        problem: RestoreProblem,
    },
    /// The setup code was wrong.
    WrongCode,
    /// Too many wrong codes: wait this long.
    TooManyAttempts {
        /// Seconds to wait.
        retry_after_seconds: i64,
    },
    /// Only the household's Admin, in Admin mode (or, on a fresh server, the setup code).
    NotAllowed,
    /// It failed, or the server couldn't do it right now (logged; nothing was changed).
    Unavailable,
}

/// A photo size as an upload's query names it.
const fn size_query(size: crate::attachment::PhotoSize) -> &'static str {
    match size {
        crate::attachment::PhotoSize::Small => "small",
        crate::attachment::PhotoSize::Medium => "medium",
        crate::attachment::PhotoSize::Large => "large",
    }
}

/// A file the server stored from an upload, with what it found out about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadedFile {
    /// The file as stored (a photo as the server kept it: a correctly sized JPEG).
    pub file: crate::attachment::StoredFile,
    /// What it is (none for a photo's metadata).
    pub file_type: Option<crate::attachment::FileType>,
    /// The thumbnail the server made (photos and PDF thumbnails).
    pub thumbnail: Option<crate::attachment::StoredFile>,
    /// A photo's width and height, in pixels.
    pub pixels: Option<(u32, u32)>,
    /// A PDF's page count.
    pub pages: Option<u32>,
}

/// The answer to an upload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum UploadOutcome {
    /// Stored.
    Uploaded {
        /// What was stored.
        uploaded: UploadedFile,
    },
    /// The person may not upload (nobody signed in, or no role that adds attachments).
    NotAllowed,
    /// The file was refused.
    Invalid {
        /// Why.
        problem: crate::attachment::AttachmentProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// Adding an attachment from files already uploaded. The server works out a photo's pixels
/// and a PDF's pages from the stored files, whatever `content` says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentInput {
    /// Which vehicle.
    pub asset: crate::asset::AssetId,
    /// What it goes on.
    pub owner: crate::attachment::AttachmentOwner,
    /// The name it was uploaded with.
    pub name: crate::attachment::FileName,
    /// The file (from [`UploadedFile::file`]).
    pub file: crate::attachment::StoredFile,
    /// Its thumbnail (from [`UploadedFile::thumbnail`]).
    pub thumbnail: Option<crate::attachment::StoredFile>,
    /// A photo's or a PDF's details.
    pub content: crate::attachment::Content,
}

/// One attachment as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentView {
    /// Its ID.
    pub id: crate::attachment::AttachmentId,
    /// The attachment.
    pub attachment: crate::attachment::Attachment,
    /// Who added it, by name.
    pub added_by_name: String,
    /// The person may move or remove it.
    pub may_change: bool,
}

/// Which file of an attachment to download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AttachmentPart {
    /// The photo or the PDF.
    File,
    /// Its thumbnail.
    Thumbnail,
    /// A photo's original (Maintainers and Admins only, #036).
    Original,
}

impl AttachmentPart {
    /// Its name in the download path.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Thumbnail => "thumbnail",
            Self::Original => "original",
        }
    }

    /// The part from its name in the path.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [Self::File, Self::Thumbnail, Self::Original]
            .into_iter()
            .find(|part| part.as_str() == text)
    }
}

/// The start of every attachment download's path.
pub const DOWNLOAD_PATH_PREFIX: &str = "/api/v1/attachments/";

/// Where one part of an attachment is downloaded: `/api/v1/attachments/<id>/<part>`.
#[must_use]
pub fn download_path(id: crate::attachment::AttachmentId, part: AttachmentPart) -> String {
    format!("{DOWNLOAD_PATH_PREFIX}{id}/{}", part.as_str())
}

/// The answer to an attachment request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum AttachmentsOutcome {
    /// What's attached to something, oldest first.
    Attachments {
        /// Each attachment.
        attachments: Vec<AttachmentView>,
        /// The person may add one here.
        may_add: bool,
        /// The person may keep a photo's original here (#036).
        may_keep_originals: bool,
    },
    /// An attachment was added or moved.
    Saved {
        /// Its ID.
        id: crate::attachment::AttachmentId,
    },
    /// Done.
    Done,
    /// There's no such vehicle, attachment, or owner (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The attachment was refused.
    Invalid {
        /// Why.
        problem: crate::attachment::AttachmentProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

// --- Official documents and license plates (milestone 8) --------------------------------

/// An official document as typed in (renewals name what they renew separately).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentInput {
    /// Which vehicle.
    pub asset: crate::asset::AssetId,
    /// What kind.
    pub doc_type: crate::document::DocumentType,
    /// Its number.
    pub number: Option<String>,
    /// Who issued it.
    pub issuer: Option<String>,
    /// When it was issued.
    pub issued_on: Option<crate::dates::CalendarDate>,
    /// When it takes effect, if not when issued.
    pub effective_on: Option<crate::dates::CalendarDate>,
    /// When it expires (none: never).
    pub expires_on: Option<crate::dates::CalendarDate>,
    /// A registration's plate.
    pub plate: Option<crate::plate::LicensePlateId>,
    /// Notes.
    pub notes: crate::notes::Notes,
    /// How early its expiry warns, instead of the household's days (#082).
    #[serde(default)]
    pub warn_days: Option<crate::due::DaySteps>,
}

/// A license plate as typed in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateInput {
    /// Which vehicle.
    pub asset: crate::asset::AssetId,
    /// Who issued it.
    pub authority: Option<crate::plate::Authority>,
    /// Its number.
    pub number: crate::plate::PlateNumber,
    /// When it was issued.
    pub issued_on: Option<crate::dates::CalendarDate>,
    /// When it expires.
    pub expires_on: Option<crate::dates::CalendarDate>,
    /// When it stopped being used.
    pub retired_on: Option<crate::dates::CalendarDate>,
    /// Notes.
    pub notes: crate::notes::Notes,
}

/// One official document as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentView {
    /// Its ID.
    pub id: crate::document::AssetDocumentId,
    /// The document.
    pub document: crate::document::AssetDocument,
    /// Where it stands on the day asked about.
    pub status: crate::document::DocumentStatus,
    /// The document that renews it, if any.
    pub renewed_by: Option<crate::document::AssetDocumentId>,
}

/// One license plate as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateView {
    /// Its ID.
    pub id: crate::plate::LicensePlateId,
    /// The plate.
    pub plate: crate::plate::LicensePlate,
    /// It's the vehicle's current plate.
    pub current: bool,
}

/// The answer to a documents or plates request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum DocumentsOutcome {
    /// One vehicle's documents (oldest first) and plates (the current one last).
    Documents {
        /// Each document.
        documents: Vec<DocumentView>,
        /// Each plate.
        plates: Vec<PlateView>,
        /// The document types the vehicle's profile lists (message keys).
        listed_types: Vec<String>,
        /// The person may add, renew, change, and remove them (a Maintainer, in that mode).
        may_change: bool,
    },
    /// A document was added, renewed, or changed.
    SavedDocument {
        /// Its ID.
        id: crate::document::AssetDocumentId,
    },
    /// A plate was added or changed.
    SavedPlate {
        /// Its ID.
        id: crate::plate::LicensePlateId,
    },
    /// Done.
    Done,
    /// There's no such vehicle, document, or plate (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The document was refused.
    InvalidDocument {
        /// Why.
        problem: crate::document::DocumentProblem,
    },
    /// The plate was refused.
    InvalidPlate {
        /// Why.
        problem: crate::plate::PlateProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// One requirement as the app shows it, with when it was last done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequirementView {
    /// Its ID.
    pub id: crate::requirement::RequirementId,
    /// The requirement.
    pub requirement: crate::requirement::Requirement,
    /// The latest finished task that did it, if any.
    pub last_done: Option<crate::requirement::DoneTask>,
    /// Where it stands (open, complied, active, not applicable).
    pub status: crate::requirement::RequirementStatus,
    /// When it comes due, if it's on the schedule with a rule that can be worked out (#082).
    #[serde(default)]
    pub due: Option<crate::due::Due>,
}

/// What a due item is about, with what the screens need to name it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum DueSubject {
    /// A requirement on the schedule.
    Requirement {
        /// Its ID.
        id: crate::requirement::RequirementId,
        /// Its name.
        name: crate::label::Label,
    },
    /// An official document with an expiry.
    Document {
        /// Its ID.
        id: crate::document::AssetDocumentId,
        /// What kind (named by the screens, #066).
        doc_type: crate::document::DocumentType,
    },
}

/// One thing that comes due on a vehicle, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueEntry {
    /// What it is.
    pub subject: DueSubject,
    /// Where it stands.
    pub due: crate::due::Due,
}

/// The answer to "what's due on this vehicle?" (#082).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum DueOutcome {
    /// Everything that comes due, most urgent first.
    Due {
        /// The entries.
        entries: Vec<DueEntry>,
    },
    /// No such vehicle, or not one the person can see.
    NotFound,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer to "is this vehicle ready to use?" (#086): each of its usages, the default first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ReadinessOutcome {
    /// Readiness for each usage.
    Readiness {
        /// Them, the default first.
        usages: Vec<crate::readiness::Readiness>,
    },
    /// No such vehicle, or not one the person can see.
    NotFound,
    /// The server couldn't do it right now.
    Unavailable,
}

/// A vehicle's fuel economy (#085): for its Fuel tab and its Overview.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelView {
    /// Its stretches, each fill-up's part, the averages, and the breakdowns.
    pub summary: crate::fuel::FuelSummary,
    /// The towed vehicles' names, for the breakdowns.
    pub towed_names: Vec<(crate::asset::AssetId, String)>,
    /// When its latest fill-up was.
    pub last_fill: Option<crate::time::UnixMillis>,
}

/// The answer to "how is this vehicle's fuel economy?" (#085).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum FuelOutcome {
    /// The figures.
    Fuel {
        /// Them (boxed: far larger than the other answers).
        view: Box<FuelView>,
    },
    /// No such vehicle, or not one the person can see.
    NotFound,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer to "what did the household's vehicles cost?" (#092).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ReportOutcome {
    /// Household costs.
    Costs {
        /// The report (boxed: far larger than the other answer).
        report: Box<crate::report::HouseholdCosts>,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// Something coming due on one of the person's vehicles, for Due & squawks (#083).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetDue {
    /// The vehicle.
    pub asset: crate::asset::AssetId,
    /// Its name.
    pub vehicle: String,
    /// What comes due, and where it stands.
    pub entry: DueEntry,
    /// The vehicle's meters its rules count on, for what's left.
    #[serde(default)]
    pub meters: Vec<(crate::meter::MeterId, crate::meter::Meter)>,
}

/// An open or deferred squawk on one of the person's vehicles, for Due & squawks (#083).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetSquawk {
    /// The vehicle.
    pub asset: crate::asset::AssetId,
    /// Its name.
    pub vehicle: String,
    /// The squawk.
    pub view: SquawkView,
}

/// Due & squawks: across the vehicles the Garage shows the person (#083).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetView {
    /// What comes due (Coming up or more urgent), most urgent first, then by vehicle.
    pub due: Vec<FleetDue>,
    /// Open and deferred squawks: the most severe first, then the oldest.
    pub squawks: Vec<FleetSquawk>,
    /// The fleet strip's counts.
    pub counts: crate::due::FleetCounts,
}

/// The answer to "what's due, and what's open, across my vehicles?" (#083).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum FleetOutcome {
    /// The list.
    Fleet {
        /// It.
        view: FleetView,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// A reference document as typed in (everything but who added it and when).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceInput {
    /// See [`crate::reference::ReferenceDocument::doc_type`].
    pub doc_type: crate::reference::ReferenceType,
    /// See [`crate::reference::ReferenceDocument::authority`].
    pub authority: Option<String>,
    /// See [`crate::reference::ReferenceDocument::numbers`].
    pub numbers: Vec<crate::reference::ReferenceNumber>,
    /// See [`crate::reference::ReferenceDocument::title`].
    pub title: String,
    /// See [`crate::reference::ReferenceDocument::description`].
    pub description: crate::notes::Notes,
    /// See [`crate::reference::ReferenceDocument::remedy`].
    pub remedy: crate::notes::Notes,
    /// See [`crate::reference::ReferenceDocument::issued_on`].
    pub issued_on: Option<crate::dates::CalendarDate>,
    /// See [`crate::reference::ReferenceDocument::effective_on`].
    pub effective_on: Option<crate::dates::CalendarDate>,
    /// See [`crate::reference::ReferenceDocument::revision`].
    pub revision: Option<String>,
    /// See [`crate::reference::ReferenceDocument::supersedes`].
    pub supersedes: Option<crate::reference::ReferenceDocumentId>,
    /// See [`crate::reference::ReferenceDocument::applicability`].
    pub applicability: crate::notes::Notes,
    /// See [`crate::reference::ReferenceDocument::url`].
    pub url: Option<String>,
}

/// The requirement a new reference document starts with, on one vehicle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceLink {
    /// Which vehicle.
    pub asset: crate::asset::AssetId,
    /// The requirement's name (e.g. a shortened title).
    pub name: crate::label::Label,
    /// One-time (most recalls) or recurring.
    pub mode: crate::requirement::ComplianceMode,
    /// Whether it applies.
    pub applicability: crate::requirement::Applicability,
}

/// One reference document as the person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceView {
    /// Its ID.
    pub id: crate::reference::ReferenceDocumentId,
    /// The document.
    pub document: crate::reference::ReferenceDocument,
    /// The vehicles linking it that the person can see, with their names.
    pub vehicles: Vec<(crate::asset::AssetId, String)>,
    /// The person may change it or its attachments (a Maintainer of every linked vehicle, or
    /// the household's Admin in Admin mode).
    pub may_change: bool,
}

/// The answer to a reference document request (#068).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ReferencesOutcome {
    /// The reference documents the person can read, by title.
    References {
        /// Each one.
        references: Vec<ReferenceView>,
    },
    /// One reference document.
    Reference {
        /// It.
        view: Box<ReferenceView>,
    },
    /// A reference document was added (with its first requirement) or changed.
    Saved {
        /// Its ID.
        id: crate::reference::ReferenceDocumentId,
        /// The requirement it started with, when it was added.
        requirement: Option<crate::requirement::RequirementId>,
    },
    /// Done.
    Done,
    /// There's no such reference document or vehicle (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The reference document was refused.
    Invalid {
        /// Why.
        problem: crate::reference::ReferenceProblem,
    },
    /// The requirement it starts with was refused.
    InvalidRequirement {
        /// Why.
        problem: crate::requirement::RequirementProblem,
    },
    /// It can't be removed while a requirement links it.
    InUse,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer to a requirements or bundles request (a vehicle's maintenance schedule).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ScheduleOutcome {
    /// One vehicle's schedule.
    Schedule {
        /// Its requirements (turned-off ones too), by name.
        requirements: Vec<RequirementView>,
        /// Its bundles, by name.
        bundles: Vec<(crate::requirement::BundleId, crate::requirement::Bundle)>,
        /// Its specs, by name (#084).
        #[serde(default)]
        specs: Vec<(crate::spec::SpecId, crate::spec::Spec)>,
        /// Its usages, the default first (#086).
        #[serde(default)]
        usages: Vec<(crate::usage::UsageId, crate::usage::Usage)>,
        /// The person may change it (a Maintainer or higher, in that mode).
        may_configure: bool,
    },
    /// A requirement was added or changed.
    SavedRequirement {
        /// Its ID.
        id: crate::requirement::RequirementId,
    },
    /// A bundle was added or changed.
    SavedBundle {
        /// Its ID.
        id: crate::requirement::BundleId,
    },
    /// A spec was added or changed (#084).
    SavedSpec {
        /// Its ID.
        id: crate::spec::SpecId,
    },
    /// A usage was added or changed (#086).
    SavedUsage {
        /// Its ID.
        id: crate::usage::UsageId,
    },
    /// A schedule was copied from another vehicle, or a template applied (#084).
    Copied {
        /// How many requirements were copied.
        requirements: usize,
        /// How many bundles were copied.
        bundles: usize,
        /// How many specs were copied.
        #[serde(default)]
        specs: usize,
        /// Meter rules left out, as "requirement: meter" (no matching meter).
        left_out: Vec<(crate::label::Label, crate::label::Label)>,
    },
    /// Done.
    Done,
    /// There's no such vehicle, requirement, or bundle (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// The requirement or bundle was refused.
    Invalid {
        /// Why.
        problem: crate::requirement::RequirementProblem,
    },
    /// The spec was refused (#084).
    InvalidSpec {
        /// Why.
        problem: crate::spec::SpecProblem,
    },
    /// The usage was refused (#086).
    InvalidUsage {
        /// Why.
        problem: crate::usage::UsageProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// Settings → Labor rates (phaseplan-6.md 2f, #089): the household's rate and its shops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopsView {
    /// The household's labor rate, if it has one.
    pub household_rate: Option<crate::shop::LaborRate>,
    /// The household's currency, which every rate is in.
    pub currency: crate::preferences::CurrencyCode,
    /// The household's shops, by name.
    pub shops: Vec<(crate::shop::ShopId, crate::shop::Shop)>,
    /// The person may change them (a Maintainer or higher, in that mode).
    pub may_manage: bool,
}

/// The answer to a shops or labor rate request (phaseplan-6.md 2f).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ShopsOutcome {
    /// The rate and the shops.
    Shops {
        /// They.
        view: ShopsView,
    },
    /// A shop was added or changed.
    Saved {
        /// Its ID.
        id: crate::shop::ShopId,
    },
    /// Done (a shop removed, or the household's rate set).
    Done,
    /// There's no such shop.
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// Refused.
    Invalid {
        /// Why.
        problem: crate::shop::ShopProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// One custom role as listed (#091): the role, and how many people hold it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleSummary {
    /// Its ID.
    pub id: crate::custom_role::CustomRoleId,
    /// The role.
    pub role: crate::custom_role::CustomRole,
    /// How many people hold it, anywhere.
    pub holders: usize,
}

/// Manage → Roles (phaseplan-6.md 4d, #091): the household's custom roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolesView {
    /// The custom roles, by name.
    pub roles: Vec<RoleSummary>,
    /// The person may change them (the household's Admin, in Admin mode).
    pub may_manage: bool,
}

/// The answer to a custom roles request (phaseplan-6.md 4c).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum RolesOutcome {
    /// The roles.
    Roles {
        /// They.
        view: RolesView,
    },
    /// A role was added or changed.
    Saved {
        /// Its ID.
        id: crate::custom_role::CustomRoleId,
    },
    /// Done (a role removed, with its grants).
    Done,
    /// There's no such role.
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// Refused.
    Invalid {
        /// Why.
        problem: crate::custom_role::RoleProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// Manage → Vehicle types (phaseplan-6.md 3e, #090): the household's types, and what the editor
/// offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypesView {
    /// The household's types, by name.
    pub types: Vec<(
        crate::vehicle_type::VehicleTypeId,
        crate::vehicle_type::VehicleType,
    )>,
    /// The household's templates, by name, for a type to name one.
    pub templates: Vec<(crate::template::TemplateId, crate::label::Label)>,
    /// The person may change them (the household's Admin, in Admin mode).
    pub may_manage: bool,
}

/// The answer to a vehicle types request (phaseplan-6.md 3e).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum TypesOutcome {
    /// The types.
    Types {
        /// They.
        view: TypesView,
    },
    /// A type was added or changed.
    Saved {
        /// Its ID.
        id: crate::vehicle_type::VehicleTypeId,
    },
    /// Done (a type removed).
    Done,
    /// There's no such type.
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// Refused.
    Invalid {
        /// Why.
        problem: crate::vehicle_type::TypeProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// A household template as listed (#084).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateSummary {
    /// Its ID.
    pub id: crate::template::TemplateId,
    /// Its name.
    pub name: crate::label::Label,
    /// What it holds.
    pub counts: crate::template::TemplateCounts,
}

/// The Templates screen (#084).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplatesView {
    /// The household's templates, by name.
    pub templates: Vec<TemplateSummary>,
    /// The vehicles the person may apply one to (they may change its schedule, and it has
    /// none yet), by name.
    pub apply_to: Vec<(crate::asset::AssetId, String)>,
    /// The person may rename and remove templates (the household's Admin, in Admin mode).
    pub may_manage: bool,
}

/// The answer to a templates request (#084).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum TemplatesOutcome {
    /// The Templates screen.
    Templates {
        /// It.
        view: TemplatesView,
    },
    /// A template was saved or renamed.
    Saved {
        /// Its ID.
        id: crate::template::TemplateId,
    },
    /// A template was applied (as a copied schedule).
    Applied {
        /// How many requirements were copied.
        requirements: usize,
        /// How many bundles were copied.
        bundles: usize,
        /// How many specs were copied.
        specs: usize,
        /// Meter rules left out, as "requirement: meter" (no matching meter).
        left_out: Vec<(crate::label::Label, crate::label::Label)>,
    },
    /// Done.
    Done,
    /// There's no such template or vehicle (or the person can't see it).
    NotFound,
    /// The person's roles or mode don't allow it.
    NotAllowed,
    /// Refused: the vehicle already has a schedule, or the vehicle has nothing to save.
    Invalid {
        /// Why.
        problem: crate::requirement::RequirementProblem,
    },
    /// The server couldn't do it right now.
    Unavailable,
}

/// What to do with a message (decision #050).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MarkMessage {
    /// Mark it read.
    Read,
    /// Put it away (it's also marked read).
    Dismiss,
    /// Hide a due message until a time or its meter passes, whichever comes first (#083; it's
    /// also marked read).
    Snooze {
        /// For how long.
        request: crate::inbox::SnoozeRequest,
    },
    /// Bring a snoozed message back now.
    Wake,
}

/// The answer to a message center request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum InboxOutcome {
    /// The person's inbox (after any change).
    Inbox {
        /// What they can see, unread first.
        inbox: crate::inbox::Inbox,
    },
    /// There's no message with that key for this person (gone, or not theirs to see).
    NotFound,
    /// That snooze can't be used: only due messages snooze, for 1 to 366 days and/or an
    /// amount more than zero on an item with a meter that counts up (#083).
    BadSnooze,
    /// The server couldn't do it right now (e.g. it's refusing changes).
    Unavailable,
}

/// The answer to a password change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum ChangePasswordOutcome {
    /// Changed. Other sessions of this user were signed out.
    Changed,
    /// The current password is wrong.
    WrongPassword,
    /// The new password breaks a rule.
    InvalidNewPassword {
        /// Which rule.
        reason: crate::user::PasswordError,
    },
    /// Not signed in.
    NotSignedIn,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer to a sign-in attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum SignInOutcome {
    /// Signed in. The web app gets a session cookie; `token` is set only when the caller
    /// asked for it (the desktop app, which sends it as `Authorization: Bearer`), so a
    /// web page's scripts never see it.
    SignedIn {
        /// Who signed in.
        session: SessionInfo,
        /// The session token, for the desktop app.
        token: Option<crate::secret::Secret>,
    },
    /// Unknown username or wrong password (deliberately not saying which).
    InvalidCredentials,
    /// Too many failed attempts; try again after this many seconds.
    TooManyAttempts {
        /// How long to wait.
        retry_after_seconds: i64,
    },
    /// The server couldn't check right now.
    Unavailable,
}

/// The answer to a mode switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum SwitchModeOutcome {
    /// Now in this mode.
    Switched {
        /// The new mode.
        mode: crate::access::ActiveMode,
    },
    /// The user's roles don't allow that mode.
    NotAllowed,
    /// Admin mode needs the password, and it was wrong.
    WrongPassword,
    /// Admin mode needs the person's PIN (they chose one; phaseplan-6.md 4e), and it was wrong.
    WrongPin,
    /// Too many wrong passwords or PINs (they count toward the sign-in limit); try again
    /// after this many seconds.
    TooManyAttempts {
        /// How long to wait.
        retry_after_seconds: i64,
    },
    /// Not signed in.
    NotSignedIn,
    /// The server couldn't switch right now.
    Unavailable,
}

/// The answer about an Admin's way into Admin mode: their password, or a PIN (sub-plan 04
/// §4.2; phaseplan-6.md 4e).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum AdminPinOutcome {
    /// Whether they enter Admin mode with a PIN.
    Status {
        /// They chose a PIN (otherwise their password).
        has_pin: bool,
    },
    /// The PIN was set or cleared.
    Done,
    /// Their password, asked to confirm, was wrong.
    WrongPassword,
    /// The PIN isn't 6 to 12 digits.
    Invalid {
        /// Why.
        reason: crate::user::PinError,
    },
    /// Only someone who can enter Admin mode has a choice.
    NotAllowed,
    /// Not signed in.
    NotSignedIn,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer to asking for a password reset or recovery code (phaseplan-6.md 4h): the same
/// whatever was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryAsked {
    /// The server sends reset links by email, so one may be on its way (only to an address the
    /// account has).
    pub email: bool,
}

/// The answer about the server's email (Settings → Household, phaseplan-6.md 4h).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum EmailOutcome {
    /// How it's set up.
    Status {
        /// The setup (never the password).
        setup: crate::email::EmailSetup,
        /// The signed-in Admin's own address, where a test goes.
        your_address: Option<String>,
    },
    /// The test email was sent.
    Sent,
    /// The Admin has no email address to send the test to.
    NoAddress,
    /// Email isn't set up.
    Off,
    /// The mail server refused it or couldn't be reached (the server's log says why).
    Failed,
    /// Only the household's Admin, in Admin mode.
    NotAllowed,
    /// Not signed in.
    NotSignedIn,
    /// The server couldn't do it right now.
    Unavailable,
}

/// The answer about a person's email address (phaseplan-6.md 4h).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum EmailAddressOutcome {
    /// Their address now.
    Current {
        /// The address, if any.
        address: Option<String>,
    },
    /// Refused.
    Invalid {
        /// Why.
        reason: crate::email::EmailError,
    },
    /// Only the household's Admin (in Admin mode) changes another person's.
    NotAllowed,
    /// No such person.
    NotFound,
    /// Not signed in.
    NotSignedIn,
    /// The server couldn't do it right now.
    Unavailable,
}

// --- Importing past fuel-ups (phaseplan-6.md 8d, #095) -------------------------------------

/// Where a spreadsheet of past fuel-ups is uploaded, with `?asset=<vehicle ID>`: its body is
/// the file (CSV or `.xlsx`), streamed to disk; the answer is a [`FuelImportOutcome`].
pub const FUEL_IMPORT_UPLOAD_PATH: &str = "/api/v1/fuel-import/upload";

/// One of a file's columns: its heading, its first values, and what it's suggested to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelImportColumn {
    /// Its heading.
    pub heading: String,
    /// Its first few values (empty ones left out).
    pub samples: Vec<String>,
    /// What it's suggested to hold.
    pub suggested: crate::fuel_import::ColumnKind,
}

/// An uploaded file's sheet, read (step ①, for step ②).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelImportFile {
    /// The upload, to check and import.
    pub upload: UploadToken,
    /// A workbook's sheets' names (none for CSV).
    pub sheets: Vec<String>,
    /// The sheet read (0 for CSV).
    pub sheet: usize,
    /// Its columns.
    pub columns: Vec<FuelImportColumn>,
    /// How many rows it has under its headings.
    pub rows: usize,
    /// The orders its dates can be read in, with the suggested columns (one: no need to ask).
    pub date_orders: Vec<crate::sheet_utils::DateOrder>,
}

/// A row fixed by hand (sketch 3A's **Fix…**).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixedRow {
    /// Its row in the sheet (see [`crate::fuel_import::RowTrouble::row`]).
    pub row: usize,
    /// Its cells, in column order.
    pub values: Vec<String>,
}

/// How to read an upload's rows (step ②), and the rows fixed by hand (step ③).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelImportSettings {
    /// The vehicle.
    pub asset: crate::asset::AssetId,
    /// The sheet (0 for CSV).
    pub sheet: usize,
    /// What each column holds.
    pub columns: Vec<crate::fuel_import::ColumnKind>,
    /// The order the dates are written in.
    pub order: crate::sheet_utils::DateOrder,
    /// The currency when a row doesn't say.
    pub currency: crate::preferences::CurrencyCode,
    /// Whether a fill-up is to full when a row doesn't say.
    pub full_by_default: bool,
    /// The time of day for rows with only a date, in minutes after midnight (noon is 720).
    pub minutes: u16,
    /// The time zone when neither a row nor its place gives one (the person's).
    pub zone: crate::location::TimeZone,
    /// Where the rows with no place, or none found, were.
    pub place: Option<crate::event::EventLocation>,
    /// The rows fixed by hand.
    pub fixed: Vec<FixedRow>,
}

/// A place as the file wrote it, and what it was matched to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceMatch {
    /// As written ("Asheville, NC").
    pub text: String,
    /// The place found, if one was.
    pub place: Option<crate::location::Place>,
    /// How many rows give it.
    pub rows: usize,
}

/// What importing would do (step ③, sketch 3A).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelImportCheck {
    /// What the columns still need (then nothing is read).
    pub missing: Vec<MessageId>,
    /// How many rows are ready to go in.
    pub ready: usize,
    /// The first and last ready fuel-ups' dates (`2024-03-14`).
    pub span: Option<(String, String)>,
    /// Each row that won't go in, and why.
    pub troubles: Vec<crate::fuel_import::RowTrouble>,
    /// The places the rows give, and what each was matched to.
    pub places: Vec<PlaceMatch>,
}

/// Why an uploaded file can't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FuelImportProblem {
    /// Over 20 MB.
    TooLarge,
    /// More than 20,000 rows.
    TooManyRows,
    /// Not CSV or a workbook that can be read (or no such sheet).
    Unreadable,
    /// Headings, but no rows.
    Empty,
    /// The upload is gone (a day old, or imported): upload it again.
    UploadGone,
}

impl FuelImportProblem {
    /// The message explaining the problem.
    #[must_use]
    pub const fn message(self) -> MessageId {
        match self {
            Self::TooLarge => messages::FUEL_IMPORT_TOO_LARGE,
            Self::TooManyRows => messages::FUEL_IMPORT_TOO_MANY_ROWS,
            Self::Unreadable => messages::FUEL_IMPORT_UNREADABLE,
            Self::Empty => messages::FUEL_IMPORT_EMPTY,
            Self::UploadGone => messages::IMPORT_UPLOAD_GONE,
        }
    }
}

/// The answer to each step of importing fuel-ups (phaseplan-6.md 8d).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum FuelImportOutcome {
    /// Uploaded (or another sheet chosen) and read.
    File {
        /// The sheet's columns.
        file: Box<FuelImportFile>,
    },
    /// Checked: what importing would do.
    Checked {
        /// What it would do.
        check: Box<FuelImportCheck>,
    },
    /// Imported: the ready rows went in, together.
    Imported {
        /// How many fuel-ups went in.
        imported: usize,
        /// The file's headings, for the rows not imported.
        headings: Vec<String>,
        /// The rows not imported, and why (to download as a CSV,
        /// [`crate::fuel_import::not_imported_csv`]).
        not_imported: Vec<crate::fuel_import::RowTrouble>,
    },
    /// The file can't be read.
    Refused {
        /// Why.
        problem: FuelImportProblem,
    },
    /// The vehicle isn't there, or the person can't see it.
    NotFound,
    /// Only a Maintainer on the vehicle, in Maintainer mode or above.
    NotAllowed,
    /// The server couldn't do it right now.
    Unavailable,
}

/// Servers from before the `healthy` field had no health check, so treat them as healthy.
const fn healthy_by_default() -> bool {
    true
}

/// The server's reply to a ping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pong {
    /// The server's clock, as Unix epoch milliseconds (UTC).
    pub server_time_ms: i64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn handshakes_from_older_servers_count_as_healthy() {
        let older = r#"{"app_version":"0.1.0","api_version":1,"min_supported_api_version":1,"server_time_ms":0}"#;
        let handshake: Handshake = serde_json::from_str(older).unwrap();
        assert!(handshake.healthy);
    }

    use super::*;
    use crate::i18n::Translator;

    #[test]
    fn api_version_check_accepts_supported_range() {
        for version in MIN_SUPPORTED_API_VERSION..=API_VERSION {
            assert_eq!(check_client_api_version(version), Ok(()));
        }
    }

    #[test]
    fn client_older_than_minimum_is_too_old() {
        assert_eq!(
            check_client_api_version(MIN_SUPPORTED_API_VERSION - 1),
            Err(ApiError::ClientTooOld)
        );
    }

    #[test]
    fn client_newer_than_server_is_too_new() {
        assert_eq!(
            check_client_api_version(API_VERSION + 1),
            Err(ApiError::ClientTooNew)
        );
    }

    #[test]
    fn api_version_header_parses_whole_numbers_only() {
        assert_eq!(parse_api_version("1"), Ok(1));
        assert_eq!(parse_api_version(" 2 "), Ok(2));
        for bad in ["", "v1", "1.0", "-1", "one"] {
            assert_eq!(
                parse_api_version(bad),
                Err(ApiError::MalformedApiVersion),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn every_api_error_has_a_status_and_message() {
        let english = Translator::english();
        for error in ApiError::ALL {
            assert!((400..600).contains(&error.http_status()), "{error:?}");
            assert!(english.has(error.message()), "{error:?}");
            assert!(!error.description().is_empty());
        }
    }

    #[test]
    fn api_errors_serialize_as_kebab_case_codes() {
        assert_eq!(
            serde_json::to_string(&ApiError::InvalidCredential)
                .ok()
                .as_deref(),
            Some(r#""invalid-credential""#)
        );
        assert_eq!(
            serde_json::from_str::<ApiError>(r#""client-too-old""#).ok(),
            Some(ApiError::ClientTooOld)
        );
    }

    #[test]
    fn only_credential_problems_count_as_auth_failures() {
        let auth: Vec<ApiError> = ApiError::ALL
            .into_iter()
            .filter(|e| e.is_auth_failure())
            .collect();
        assert_eq!(
            auth,
            [
                ApiError::MissingCredential,
                ApiError::InvalidCredential,
                ApiError::AuthNotConfigured,
                ApiError::DeviceSignature
            ]
        );
    }

    #[test]
    fn upload_purposes_round_trip_through_their_query() {
        use crate::attachment::PhotoSize;
        for purpose in [
            UploadPurpose::Photo {
                size: PhotoSize::Small,
            },
            UploadPurpose::Photo {
                size: PhotoSize::Large,
            },
            UploadPurpose::Original,
            UploadPurpose::PhotoMetadata,
            UploadPurpose::Document,
            UploadPurpose::DocumentThumbnail,
            UploadPurpose::ScannedPages {
                size: PhotoSize::Medium,
            },
        ] {
            assert_eq!(
                UploadPurpose::from_query(&purpose.to_query()),
                Some(purpose)
            );
        }
        assert_eq!(
            UploadPurpose::from_query("for=photo"),
            None,
            "a photo needs a size"
        );
        assert_eq!(UploadPurpose::from_query("for=scanned-pages"), None);
        assert_eq!(UploadPurpose::from_query("for=video"), None);
        assert_eq!(
            AttachmentPart::parse("thumbnail"),
            Some(AttachmentPart::Thumbnail)
        );
        assert_eq!(AttachmentPart::parse("raw"), None);
    }

    #[test]
    fn an_upload_token_is_32_lowercase_hex_digits() {
        let token = UploadToken::from_bytes([0xAB; 16]);
        assert_eq!(token.as_str(), "ab".repeat(16));
        assert_eq!(UploadToken::try_from("ab".repeat(16)), Ok(token));
        for bad in ["AB".repeat(16), "ab".repeat(15), "../etc/passwd".to_owned()] {
            assert!(UploadToken::try_from(bad).is_err());
        }
    }

    #[test]
    fn an_export_request_reads_back_from_its_query() {
        let request = ExportRequest {
            options: crate::archive::ExportOptions {
                files: true,
                originals: false,
                coordinates: true,
            },
            zone: crate::location::TimeZone::parse("America/Chicago").unwrap(),
        };
        let query = request.to_query();
        assert_eq!(
            query,
            "files=1&originals=0&coordinates=1&zone=America/Chicago"
        );
        assert_eq!(ExportRequest::from_query(&query), Some(request));
        assert_eq!(
            ExportRequest::from_query("files=1&originals=0&zone=UTC"),
            None,
            "every option is named"
        );
        assert_eq!(
            ExportRequest::from_query("files=yes&originals=0&coordinates=0&zone=UTC"),
            None
        );
        let asset = crate::asset::AssetId::generate(
            crate::time::UnixMillis::EPOCH,
            [0; crate::id::RANDOM_BYTES],
        )
        .unwrap();
        assert_eq!(
            export_vehicle_path(asset),
            format!("/api/v1/export/vehicle/{asset}")
        );
    }
}
