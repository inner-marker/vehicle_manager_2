//! Typed message IDs, so code can only refer to messages that are declared.

/// The ID of one message in the Fluent catalog, e.g. `nav-garage`.
///
/// Only the constants in [`messages`] exist, so a mistyped ID is a compile error,
/// and a test checks every constant has an English message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageId(&'static str);

impl MessageId {
    /// The message's ID as written in the `.ftl` file.
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// An ID outside [`messages`], for tests of undeclared or ad-hoc catalogs.
    #[cfg(test)]
    pub(crate) const fn for_test(id: &'static str) -> Self {
        Self(id)
    }

    /// The declared message with ID `id`, if there's one.
    #[must_use]
    pub fn find(id: &str) -> Option<Self> {
        messages::ALL
            .iter()
            .copied()
            .find(|message| message.0 == id)
    }
}

/// Sent as its ID (`"fuel-import-no-date"`), so an answer can name a message (phaseplan-6.md
/// 8d: each row's problem).
impl serde::Serialize for MessageId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

/// Read from its ID; one that isn't declared is refused.
impl<'de> serde::Deserialize<'de> for MessageId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        Self::find(&id).ok_or_else(|| serde::de::Error::custom("not a message ID"))
    }
}

/// Declares each message constant and the [`messages::ALL`] list in one place,
/// so a constant can't be added without being covered by the catalog test.
macro_rules! define_messages {
    ($($(#[$doc:meta])* $name:ident => $id:literal,)+) => {
        /// Every message the app can show. Names mirror the `.ftl` IDs.
        pub mod messages {
            use super::MessageId;

            $(
                $(#[$doc])*
                pub const $name: MessageId = MessageId($id);
            )+

            /// Every declared message, in declaration order.
            pub const ALL: &[MessageId] = &[$($name),+];
        }
    };
}

define_messages! {
    /// Navigation: the home screen with one card per vehicle.
    NAV_GARAGE => "nav-garage",
    /// Navigation: maintenance coming due, and open squawks.
    NAV_DUE_AND_SQUAWKS => "nav-due-and-squawks",
    /// Navigation: the in-app message center.
    NAV_MESSAGES => "nav-messages",
    /// Navigation: every event across vehicles, newest first.
    NAV_TIMELINE => "nav-timeline",
    /// Navigation: history reports and exports.
    NAV_REPORTS => "nav-reports",
    /// Navigation: managing vehicles.
    NAV_VEHICLES => "nav-vehicles",
    /// Navigation: app settings.
    NAV_SETTINGS => "nav-settings",
    /// Navigation: the debug log viewer and export.
    NAV_DIAGNOSTICS => "nav-diagnostics",
    /// Navigation: the help pages (#096).
    NAV_HELP => "nav-help",
    /// "N open squawks"; takes `count` (number).
    OPEN_SQUAWK_COUNT => "open-squawk-count",

    /// Screen title: one vehicle's overview.
    SCREEN_VEHICLE_DETAIL => "screen-vehicle-detail",
    /// Screen title: logging a new event.
    SCREEN_LOG_EVENT => "screen-log-event",
    /// Screen title: no screen at this address.
    SCREEN_NOT_FOUND => "screen-not-found",
    /// Not-found screen: link back to the home screen.
    NOT_FOUND_BACK => "not-found-back",
    /// Placeholder body for screens not built yet.
    PLACEHOLDER_COMING_SOON => "placeholder-coming-soon",

    /// Button: start logging an event (fuel-up, reading, squawk, maintenance).
    ACTION_LOG => "action-log",
    /// Button: reload what's shown.
    ACTION_REFRESH => "action-refresh",
    /// Button label for screen readers: open the navigation menu.
    MENU_OPEN => "menu-open",
    /// Button label for screen readers: close the navigation menu.
    MENU_CLOSE => "menu-close",

    /// Theme switcher label.
    THEME_LABEL => "theme-label",
    /// Theme option: light.
    THEME_LIGHT => "theme-light",
    /// Theme option: dark.
    THEME_DARK => "theme-dark",
    /// Theme option: follow the operating system.
    THEME_SYSTEM => "theme-system",

    /// Log viewer: minimum level filter label.
    LOG_VIEWER_MIN_LEVEL => "log-viewer-min-level",
    /// Log viewer: area filter label.
    LOG_VIEWER_AREA => "log-viewer-area",
    /// Log viewer: area filter option for every area.
    LOG_VIEWER_ALL_AREAS => "log-viewer-all-areas",
    /// Log viewer: column heading for the entry time.
    LOG_VIEWER_TIME => "log-viewer-time",
    /// Log viewer: column heading for the level.
    LOG_VIEWER_LEVEL => "log-viewer-level",
    /// Log viewer: column heading for the message.
    LOG_VIEWER_MESSAGE => "log-viewer-message",
    /// Log viewer: how many entries are shown; takes `count` (number).
    LOG_VIEWER_ENTRY_COUNT => "log-viewer-entry-count",
    /// Log viewer: nothing matches the filters.
    LOG_VIEWER_EMPTY => "log-viewer-empty",
    /// Log viewer: logging didn't start, so there is nothing to show.
    LOG_VIEWER_UNAVAILABLE => "log-viewer-unavailable",

    /// Log area name: app lifecycle.
    LOG_AREA_APP => "log-area-app",
    /// Log area name: user interface.
    LOG_AREA_UI => "log-area-ui",
    /// Log area name: sync.
    LOG_AREA_SYNC => "log-area-sync",
    /// Log area name: database.
    LOG_AREA_DATABASE => "log-area-database",
    /// Log area name: authentication and permissions.
    LOG_AREA_AUTH => "log-area-auth",
    /// Log area name: standalone mode's server program on a desktop.
    LOG_AREA_STANDALONE => "log-area-standalone",

    /// Log level name: error.
    LOG_LEVEL_ERROR => "log-level-error",
    /// Log level name: warning.
    LOG_LEVEL_WARN => "log-level-warn",
    /// Log level name: info.
    LOG_LEVEL_INFO => "log-level-info",
    /// Log level name: debug.
    LOG_LEVEL_DEBUG => "log-level-debug",
    /// Log level name: trace.
    LOG_LEVEL_TRACE => "log-level-trace",

    /// Diagnostics: heading of the connection test panel.
    CONNECTION_TITLE => "connection-title",
    /// Connection panel: button that runs the version, sign-in, and health checks.
    CONNECTION_RUN_CHECKS => "connection-run-checks",
    /// Connection panel: shown while the checks run.
    CONNECTION_RUNNING => "connection-running",
    /// Connection panel: name of the API version check.
    CONNECTION_VERSION_CHECK => "connection-version-check",
    /// Connection panel: name of the signed-in check.
    CONNECTION_AUTH_CHECK => "connection-auth-check",
    /// Connection panel: a check passed.
    CONNECTION_PASS => "connection-pass",
    /// Connection panel: a check failed.
    CONNECTION_FAIL => "connection-fail",
    /// Connection panel: a check hasn't run (yet, or because an earlier one failed).
    CONNECTION_NOT_CHECKED => "connection-not-checked",
    /// Connection panel: what the server reported; takes `app_version` (text),
    /// `api_version` and `min_api_version` (numbers).
    CONNECTION_SERVER_INFO => "connection-server-info",
    /// Connection panel: ping time; takes `millis` (number).
    CONNECTION_ROUND_TRIP => "connection-round-trip",
    /// Connection panel: the request never got an answer from the server.
    CONNECTION_UNREACHABLE => "connection-unreachable",
    /// Connection panel: the server answered with something unexpected.
    CONNECTION_UNEXPECTED => "connection-unexpected",
    /// Connection panel: name of the server health check.
    CONNECTION_HEALTH_CHECK => "connection-health-check",
    /// Connection panel: the server reports a problem with its database.
    CONNECTION_SERVER_UNHEALTHY => "connection-server-unhealthy",
    /// Connection panel (desktop): label of the server address field.
    CONNECTION_SERVER_ADDRESS => "connection-server-address",
    /// Connection panel (desktop): button that saves the server address.
    CONNECTION_SAVE_ADDRESS => "connection-save-address",
    /// Connection panel (desktop): the address this run uses; takes `address` (text).
    CONNECTION_ADDRESS_IN_USE => "connection-address-in-use",
    /// Connection panel (desktop): the address was saved and applies after a restart.
    CONNECTION_ADDRESS_SAVED => "connection-address-saved",
    /// Connection panel (desktop): the settings file couldn't be written.
    CONNECTION_ADDRESS_SAVE_FAILED => "connection-address-save-failed",

    /// Server address rule: nothing was entered.
    SERVER_ADDRESS_EMPTY => "server-address-empty",
    /// Server address rule: must start with https:// (or http:// for this computer).
    SERVER_ADDRESS_UNSUPPORTED_SCHEME => "server-address-unsupported-scheme",
    /// Server address rule: http:// is only for this computer.
    SERVER_ADDRESS_INSECURE_REMOTE => "server-address-insecure-remote",
    /// Server address rule: no server name.
    SERVER_ADDRESS_MISSING_HOST => "server-address-missing-host",
    /// Server address rule: the server name has characters it can't have.
    SERVER_ADDRESS_INVALID_HOST => "server-address-invalid-host",
    /// Server address rule: the port isn't 1–65535.
    SERVER_ADDRESS_INVALID_PORT => "server-address-invalid-port",
    /// Server address rule: a path, query, or login after the server name.
    SERVER_ADDRESS_EXTRA_PARTS => "server-address-extra-parts",

    /// Username rule: 3–32 characters.
    USERNAME_WRONG_LENGTH => "username-wrong-length",
    /// Username rule: letters, digits, `.`, `-`, `_` only.
    USERNAME_INVALID_CHARACTER => "username-invalid-character",
    /// Username rule: must start with a letter or digit.
    USERNAME_MUST_START_WITH_LETTER_OR_DIGIT => "username-must-start-with-letter-or-digit",
    /// Password rule: at least 12 characters.
    PASSWORD_TOO_SHORT => "password-too-short",
    /// Password rule: at most 256 characters.
    PASSWORD_TOO_LONG => "password-too-long",
    /// Display name rule: can't be empty.
    DISPLAY_NAME_EMPTY => "display-name-empty",
    /// Display name rule: at most 64 characters.
    DISPLAY_NAME_TOO_LONG => "display-name-too-long",

    /// Refusal reason: not signed in.
    API_ERROR_MISSING_CREDENTIAL => "api-error-missing-credential",
    /// Refusal reason: the session isn't valid any more.
    API_ERROR_INVALID_CREDENTIAL => "api-error-invalid-credential",
    /// Refusal reason: the server can't check sessions.
    API_ERROR_AUTH_NOT_CONFIGURED => "api-error-auth-not-configured",
    /// Refusal reason: the app sent no API version.
    API_ERROR_MISSING_API_VERSION => "api-error-missing-api-version",
    /// Refusal reason: the API version couldn't be read.
    API_ERROR_MALFORMED_API_VERSION => "api-error-malformed-api-version",
    /// Refusal reason: the app is older than the server supports.
    API_ERROR_CLIENT_TOO_OLD => "api-error-client-too-old",
    /// Refusal reason: the app is newer than the server.
    API_ERROR_CLIENT_TOO_NEW => "api-error-client-too-new",
    /// A paired device's request wasn't signed properly (phaseplan-3.md 2b).
    API_ERROR_DEVICE_SIGNATURE => "api-error-device-signature",
    /// Too many requests (429, phaseplan-6.md 4f).
    API_ERROR_TOO_MANY_REQUESTS => "api-error-too-many-requests",

    /// Shown while the app checks who's signed in.
    LOADING => "loading",
    /// A request failed for an unexpected reason.
    SOMETHING_WENT_WRONG => "something-went-wrong",
    /// Button: cancel a dialog.
    ACTION_CANCEL => "action-cancel",
    /// Sign-in screen: heading.
    SIGN_IN_TITLE => "sign-in-title",
    /// Sign-in screen: line under the heading.
    SIGN_IN_SUBTITLE => "sign-in-subtitle",
    /// Form label: username.
    FIELD_USERNAME => "field-username",
    /// Form label: password.
    FIELD_PASSWORD => "field-password",
    /// Sign-in screen: the button.
    SIGN_IN_BUTTON => "sign-in-button",
    /// Sign-in screen: shown on the button while signing in.
    SIGN_IN_BUSY => "sign-in-busy",
    /// Sign-in error: wrong username or password (deliberately not saying which).
    SIGN_IN_WRONG => "sign-in-wrong",
    /// Too many failed attempts; takes `minutes` (number).
    TOO_MANY_ATTEMPTS => "too-many-attempts",
    /// Sign-in error: the server couldn't check.
    SIGN_IN_UNAVAILABLE => "sign-in-unavailable",
    /// Setup: which step; takes `step` (number).
    SETUP_STEP => "setup-step",
    /// Setup step 1: heading.
    SETUP_TITLE => "setup-title",
    /// Setup step 1: line under the heading.
    SETUP_SUBTITLE => "setup-subtitle",
    /// Setup step 1: where to find the code.
    SETUP_CODE_HELP => "setup-code-help",
    /// Form label: the setup code.
    FIELD_SETUP_CODE => "field-setup-code",
    /// Setup step 1: the button.
    SETUP_NEXT => "setup-next",
    /// Setup step 1: shown on the button while checking.
    SETUP_CHECKING => "setup-checking",
    /// Setup error: wrong code.
    SETUP_WRONG_CODE => "setup-wrong-code",
    /// Setup error: an Admin already exists.
    SETUP_ALREADY => "setup-already",
    /// Setup step 2: heading.
    SETUP_ACCOUNT_TITLE => "setup-account-title",
    /// Setup step 2: confirms step 1.
    SETUP_CODE_ACCEPTED => "setup-code-accepted",
    /// Form label: the person's name.
    FIELD_DISPLAY_NAME => "field-display-name",
    /// Form label: a password being chosen.
    FIELD_NEW_PASSWORD => "field-new-password",
    /// Form label: the chosen password, again.
    FIELD_PASSWORD_AGAIN => "field-password-again",
    /// Form error: the two passwords differ.
    PASSWORDS_DIFFER => "passwords-differ",
    /// Setup step 2: the button.
    SETUP_CREATE => "setup-create",
    /// Setup step 2: shown on the button while working.
    SETUP_CREATING => "setup-creating",
    /// Button: go back a step.
    ACTION_BACK => "action-back",
    /// Active mode: Driver.
    MODE_DRIVER => "mode-driver",
    /// Active mode: Maintainer.
    MODE_MAINTAINER => "mode-maintainer",
    /// Active mode: Admin.
    MODE_ADMIN => "mode-admin",
    /// Mode chip for a Viewer-only user.
    MODE_READ_ONLY => "mode-read-only",
    /// Mode menu: Admin asks for the password.
    MODE_NEEDS_PASSWORD => "mode-needs-password",
    /// Accessible label of the mode chip.
    MODE_MENU_LABEL => "mode-menu-label",
    /// Admin password dialog: heading.
    ADMIN_DIALOG_TITLE => "admin-dialog-title",
    /// Admin password dialog: explanation.
    ADMIN_DIALOG_TEXT => "admin-dialog-text",
    /// Admin password dialog: the button.
    ADMIN_DIALOG_CONFIRM => "admin-dialog-confirm",
    /// Error: the password typed isn't right.
    WRONG_PASSWORD => "wrong-password",
    /// Admin banner: the label.
    ADMIN_BANNER_LABEL => "admin-banner-label",
    /// Admin banner: the explanation.
    ADMIN_BANNER_TEXT => "admin-banner-text",
    /// Admin banner: button to leave Admin mode.
    ADMIN_BANNER_LEAVE => "admin-banner-leave",
    /// Admin banner on phones: one short line; takes `minutes` (number).
    ADMIN_BANNER_SHORT => "admin-banner-short",
    /// Accessible label of the account chip.
    ACCOUNT_MENU_LABEL => "account-menu-label",
    /// Account menu: change password.
    ACCOUNT_CHANGE_PASSWORD => "account-change-password",
    /// Account menu: sign out.
    ACCOUNT_SIGN_OUT => "account-sign-out",
    /// Change-password dialog: heading.
    PASSWORD_DIALOG_TITLE => "password-dialog-title",
    /// Form label: the current password.
    FIELD_CURRENT_PASSWORD => "field-current-password",
    /// Change-password dialog: the button.
    PASSWORD_SAVE => "password-save",
    /// Change-password: done.
    PASSWORD_CHANGED => "password-changed",
    /// Forced password change: heading.
    PASSWORD_MUST_CHANGE_TITLE => "password-must-change-title",
    /// Forced password change: explanation.
    PASSWORD_MUST_CHANGE_TEXT => "password-must-change-text",
    /// Change-password error: the current password is wrong.
    PASSWORD_CURRENT_WRONG => "password-current-wrong",

    /// Navigation: managing users (Admins only).
    NAV_USERS => "nav-users",
    /// Role: Viewer.
    ROLE_VIEWER => "role-viewer",
    /// Role: Driver.
    ROLE_DRIVER => "role-driver",
    /// Role: Maintainer.
    ROLE_MAINTAINER => "role-maintainer",
    /// Role: Admin.
    ROLE_ADMIN => "role-admin",
    /// Error: a custom role's name is taken.
    ROLE_NAME_TAKEN => "role-name-taken",
    /// Error: a custom role allows nothing.
    ROLE_NO_PERMISSIONS => "role-no-permissions",
    /// No role on all vehicles.
    ROLE_NONE => "role-none",
    /// Users: button to add a user.
    USERS_ADD => "users-add",
    /// Users: badge on the signed-in Admin.
    USERS_YOU => "users-you",
    /// Users: badge on a disabled user.
    USERS_DISABLED => "users-disabled",
    /// Users: badge on someone with a temporary password.
    USERS_TEMPORARY => "users-temporary",
    /// Users list: a person's role on all vehicles; takes `role` (text).
    USERS_ROLE_SUMMARY => "users-role-summary",
    /// Users detail: the roles heading.
    USERS_ROLES_HEADING => "users-roles-heading",
    /// Users detail: the all-vehicles role row.
    USERS_ALL_VEHICLES => "users-all-vehicles",
    /// Users detail: the account heading.
    USERS_ACCOUNT_HEADING => "users-account-heading",
    /// Users detail: reset password.
    USERS_RESET_PASSWORD => "users-reset-password",
    /// Users detail: disable.
    USERS_DISABLE => "users-disable",
    /// Users detail: enable again.
    USERS_ENABLE => "users-enable",
    /// Users detail: why the last Admin can't be disabled or demoted.
    USERS_LAST_ADMIN => "users-last-admin",
    /// Users detail: what disabling does.
    USERS_DISABLE_NOTE => "users-disable-note",
    /// Confirm dialog: disable; takes `name` (text).
    USERS_CONFIRM_DISABLE_TITLE => "users-confirm-disable-title",
    /// Confirm dialog: what disabling does.
    USERS_CONFIRM_DISABLE_TEXT => "users-confirm-disable-text",
    /// Confirm dialog: the disable button.
    USERS_CONFIRM_DISABLE => "users-confirm-disable",
    /// Confirm dialog: reset; takes `name` (text).
    USERS_CONFIRM_RESET_TITLE => "users-confirm-reset-title",
    /// Confirm dialog: what a reset does.
    USERS_CONFIRM_RESET_TEXT => "users-confirm-reset-text",
    /// Confirm dialog: the reset button.
    USERS_CONFIRM_RESET => "users-confirm-reset",
    /// Add-user dialog: heading.
    USERS_ADD_TITLE => "users-add-title",
    /// Form label: another person's name.
    FIELD_THEIR_NAME => "field-their-name",
    /// Add-user dialog: role label.
    USERS_ROLE_ON_ALL => "users-role-on-all",
    /// Add-user dialog: about the temporary password.
    USERS_ADD_NOTE => "users-add-note",
    /// Add-user dialog: the button.
    USERS_ADD_BUTTON => "users-add-button",
    /// Temporary-password dialog: heading; takes `name` (text).
    USERS_TEMP_TITLE => "users-temp-title",
    /// Temporary-password dialog: what to do with it.
    USERS_TEMP_TEXT => "users-temp-text",
    /// Temporary-password dialog: copy button.
    USERS_TEMP_COPY => "users-temp-copy",
    /// Temporary-password dialog: after copying.
    USERS_TEMP_COPIED => "users-temp-copied",
    /// Temporary-password dialog: close.
    USERS_TEMP_DONE => "users-temp-done",
    /// Temporary-password dialog: what happens next.
    USERS_TEMP_NOTE => "users-temp-note",
    /// Add-user error: the username is taken.
    USERS_USERNAME_TAKEN => "users-username-taken",
    /// Users screen outside Admin mode.
    USERS_NOT_ALLOWED => "users-not-allowed",
    /// Users detail with nobody chosen.
    USERS_SELECT_HINT => "users-select-hint",
    /// Users detail on phones: back to the list.
    USERS_BACK => "users-back",

    /// Sign-in screen: the link to recover a password.
    SIGN_IN_FORGOT_LINK => "sign-in-forgot-link",
    /// Sign-in (desktop): the recent servers' heading (phaseplan-3.md 2d).
    SIGN_IN_SERVER => "sign-in-server",
    /// Sign-in (desktop): opens the field for another server's address.
    SIGN_IN_ANOTHER_SERVER => "sign-in-another-server",
    /// Sign-in (desktop): the new server address field.
    SIGN_IN_SERVER_ADDRESS => "sign-in-server-address",
    /// Sign-in (desktop): saves the typed server address.
    SIGN_IN_USE_SERVER => "sign-in-use-server",
    /// Sign-in (desktop): another server was chosen; it takes a restart.
    SIGN_IN_REOPEN_TO_SWITCH => "sign-in-reopen-to-switch",
    /// Sign-in (desktop): the card for this computer's own server (standalone mode).
    SIGN_IN_THIS_COMPUTER => "sign-in-this-computer",
    /// Sign-in (desktop): the line under it.
    SIGN_IN_THIS_COMPUTER_DETAIL => "sign-in-this-computer-detail",
    /// Sign-in (desktop): this computer was chosen; it takes a restart.
    SIGN_IN_REOPEN_FOR_THIS_COMPUTER => "sign-in-reopen-for-this-computer",
    /// Sign-in (desktop): choosing this computer couldn't be saved.
    SIGN_IN_THIS_COMPUTER_SAVE_FAILED => "sign-in-this-computer-save-failed",
    /// Standalone mode: the server program isn't beside the app.
    STANDALONE_PROGRAM_MISSING => "standalone-program-missing",
    /// Standalone mode: the server program didn't start.
    STANDALONE_NOT_STARTED => "standalone-not-started",
    /// Standalone setup: heading.
    STANDALONE_SETUP_TITLE => "standalone-setup-title",
    /// Standalone setup: who and where.
    STANDALONE_SETUP_SUBTITLE => "standalone-setup-subtitle",
    /// Standalone setup: the database isn't encrypted by the app (#31).
    STANDALONE_SETUP_ENCRYPTION => "standalone-setup-encryption",
    /// Standalone setup's backups note: heading.
    STANDALONE_BACKUPS_TITLE => "standalone-backups-title",
    /// Standalone setup's backups note: the snapshots.
    STANDALONE_BACKUPS_SNAPSHOTS => "standalone-backups-snapshots",
    /// Standalone setup's backups note: Export backup and its reminder.
    STANDALONE_BACKUPS_EXPORT => "standalone-backups-export",
    /// Standalone setup's backups note: its button.
    STANDALONE_BACKUPS_OK => "standalone-backups-ok",
    /// A recent server: used today.
    SERVER_LAST_USED_TODAY => "server-last-used-today",
    /// A recent server: used yesterday.
    SERVER_LAST_USED_YESTERDAY => "server-last-used-yesterday",
    /// A recent server: used some days ago.
    SERVER_LAST_USED_DAYS => "server-last-used-days",
    /// Recovery: heading of the username step.
    RECOVERY_TITLE => "recovery-title",
    /// Recovery: the username step's instruction.
    RECOVERY_SUBTITLE => "recovery-subtitle",
    /// Recovery: the username step's button.
    RECOVERY_CONTINUE => "recovery-continue",
    /// Recovery: the answer everyone gets (heading).
    RECOVERY_ASK_ADMIN_TITLE => "recovery-ask-admin-title",
    /// Recovery: the answer everyone gets (line under it).
    RECOVERY_ASK_ADMIN_TEXT => "recovery-ask-admin-text",
    /// Recovery: heading above the code form.
    RECOVERY_HAVE_CODE => "recovery-have-code",
    /// Form label: the recovery code.
    FIELD_RECOVERY_CODE => "field-recovery-code",
    /// Form label: a new password replacing an old one.
    FIELD_NEW_PASSWORD_LONG => "field-new-password-long",
    /// Form label: the new password, again.
    FIELD_NEW_PASSWORD_AGAIN => "field-new-password-again",
    /// Recovery: the code form's button.
    RECOVERY_SUBMIT => "recovery-submit",
    /// Recovery: back to sign-in.
    RECOVERY_BACK => "recovery-back",
    /// Recovery error: wrong, used, or expired code.
    RECOVERY_WRONG_CODE => "recovery-wrong-code",

    /// Settings: the tab with the user's own preferences.
    SETTINGS_TAB_YOU => "settings-tab-you",
    /// Settings: the tab with the household defaults.
    SETTINGS_TAB_HOUSEHOLD => "settings-tab-household",
    /// Settings: the Devices tab (phaseplan-3.md 2e).
    SETTINGS_TAB_DEVICES => "settings-tab-devices",
    /// Devices: the note at the top.
    DEVICES_HELP => "devices-help",
    /// Devices: the chip on the device you're using.
    DEVICES_THIS_DEVICE => "devices-this-device",
    /// Devices: a browser with no name.
    DEVICES_BROWSER => "devices-browser",
    /// Devices: a paired desktop app with no name.
    DEVICES_DESKTOP => "devices-desktop",
    /// Devices: a desktop app too old to pair.
    DEVICES_DESKTOP_OLDER => "devices-desktop-older",
    /// Devices: the kind line for a paired desktop.
    DEVICES_KIND_DESKTOP => "devices-kind-desktop",
    /// Devices: the kind line for a browser.
    DEVICES_KIND_BROWSER => "devices-kind-browser",
    /// Devices: the kind line for an older desktop app.
    DEVICES_KIND_DESKTOP_OLDER => "devices-kind-desktop-older",
    /// Devices: used in the last few minutes.
    DEVICES_SEEN_NOW => "devices-seen-now",
    /// Devices: used some minutes ago.
    DEVICES_SEEN_MINUTES => "devices-seen-minutes",
    /// Devices: used some hours ago.
    DEVICES_SEEN_HOURS => "devices-seen-hours",
    /// Devices: used yesterday.
    DEVICES_SEEN_YESTERDAY => "devices-seen-yesterday",
    /// Devices: used some days ago.
    DEVICES_SEEN_DAYS => "devices-seen-days",
    /// Devices: sign one device out.
    DEVICES_SIGN_OUT => "devices-sign-out",
    /// Devices: sign out every other device.
    DEVICES_SIGN_OUT_OTHERS => "devices-sign-out-others",
    /// Devices: confirming "sign out everywhere else".
    DEVICES_SIGN_OUT_OTHERS_CONFIRM => "devices-sign-out-others-confirm",
    /// Devices: rename this device.
    DEVICES_RENAME => "devices-rename",
    /// Devices: the name field.
    DEVICES_NAME => "devices-name",
    /// Devices: nothing but this device.
    DEVICES_ONLY_THIS => "devices-only-this",
    /// Devices: something went wrong.
    DEVICES_UNAVAILABLE => "devices-unavailable",
    /// Devices: a name with nothing in it.
    DEVICES_NAME_EMPTY => "devices-name-empty",
    /// Devices: a name over 64 characters.
    DEVICES_NAME_TOO_LONG => "devices-name-too-long",
    /// Devices: a name with a line break or tab.
    DEVICES_NAME_CONTROL => "devices-name-control",
    /// Users: the button opening a person's devices.
    USERS_DEVICES => "users-devices",
    /// Users: the devices dialog's title.
    USERS_DEVICES_TITLE => "users-devices-title",
    /// Users: sign out all of a person's devices.
    USERS_DEVICES_SIGN_OUT_ALL => "users-devices-sign-out-all",
    /// Users: the person has no signed-in devices.
    USERS_DEVICES_NONE => "users-devices-none",
    /// Settings, You tab: what it's for.
    SETTINGS_YOU_HELP => "settings-you-help",
    /// Settings, Household tab: what it's for.
    SETTINGS_HOUSEHOLD_HELP => "settings-household-help",
    /// Settings, Household tab outside Admin mode.
    SETTINGS_HOUSEHOLD_ADMIN_ONLY => "settings-household-admin-only",
    /// Settings: the switch to follow the household default.
    SETTINGS_USE_HOUSEHOLD => "settings-use-household",
    /// Settings: the per-device section heading.
    SETTINGS_THIS_DEVICE => "settings-this-device",
    /// Settings: the theme row.
    SETTINGS_THEME => "settings-theme",
    /// Settings: the desktop's "keep window on top" row (phaseplan-3.md 1b).
    SETTINGS_KEEP_ON_TOP => "settings-keep-on-top",
    /// Settings: the words beside the "keep window on top" switch.
    SETTINGS_KEEP_ON_TOP_NOTE => "settings-keep-on-top-note",
    /// PIN: something other than digits (phaseplan-3.md milestone 3).
    PIN_NOT_DIGITS => "pin-not-digits",
    /// PIN: too few digits.
    PIN_TOO_SHORT => "pin-too-short",
    /// PIN: too many digits.
    PIN_TOO_LONG => "pin-too-long",
    /// PIN: one digit repeated.
    PIN_REPEATED => "pin-repeated",
    /// PIN: a run up or down.
    PIN_RUN => "pin-run",
    /// Lock after: 5 minutes.
    LOCK_AFTER_5 => "lock-after-5",
    /// Lock after: 15 minutes.
    LOCK_AFTER_15 => "lock-after-15",
    /// Lock after: 30 minutes.
    LOCK_AFTER_30 => "lock-after-30",
    /// Lock after: 60 minutes.
    LOCK_AFTER_60 => "lock-after-60",
    /// Lock after: only when the app opens.
    LOCK_AFTER_LAUNCH => "lock-after-launch",
    /// PIN: the second entry didn't match the first.
    PIN_MISMATCH => "pin-mismatch",
    /// Choose a PIN: the title.
    PIN_CHOOSE_TITLE => "pin-choose-title",
    /// Choose a PIN: the first entry's help.
    PIN_CHOOSE_HELP => "pin-choose-help",
    /// Choose a PIN: the second entry.
    PIN_CHOOSE_AGAIN => "pin-choose-again",
    /// Choose a PIN: sealing the sign-in.
    PIN_SAVING => "pin-saving",
    /// Choose a PIN: sealing or keeping it failed.
    PIN_SAVE_FAILED => "pin-save-failed",
    /// Locked: the title.
    LOCK_TITLE => "lock-title",
    /// Locked: the password form's button.
    LOCK_UNLOCK => "lock-unlock",
    /// Locked: a wrong PIN.
    LOCK_WRONG_PIN => "lock-wrong-pin",
    /// Locked: a wrong password.
    LOCK_WRONG_PASSWORD => "lock-wrong-password",
    /// Locked: wrong PINs left before only the password works.
    LOCK_PIN_TRIES_LEFT => "lock-pin-tries-left",
    /// Locked: only the password works now.
    LOCK_PASSWORD_ONLY => "lock-password-only",
    /// Locked: opening the sign-in.
    LOCK_UNLOCKING => "lock-unlocking",
    /// Locked: switch to the password.
    LOCK_USE_PASSWORD => "lock-use-password",
    /// Locked: switch back to the PIN.
    LOCK_USE_PIN => "lock-use-pin",
    /// Locked: sign out of this computer.
    LOCK_SIGN_OUT => "lock-sign-out",
    /// The sign-in card after too many wrong unlocks.
    LOCK_SIGNED_OUT => "lock-signed-out",
    /// Settings → This device: how long idle before the desktop locks.
    SETTINGS_LOCK_AFTER => "settings-lock-after",
    /// Settings → This device: the PIN row's label.
    SETTINGS_PIN => "settings-pin",
    /// Change PIN: the button and the form's title.
    PIN_CHANGE => "pin-change",
    /// Change PIN: the current PIN's field.
    PIN_CHANGE_CURRENT => "pin-change-current",
    /// Change PIN: the password's field (instead of the current PIN).
    PIN_CHANGE_PASSWORD => "pin-change-password",
    /// Change PIN: the new PIN's field.
    PIN_CHANGE_NEW => "pin-change-new",
    /// Change PIN: the new PIN again.
    PIN_CHANGE_NEW_AGAIN => "pin-change-new-again",
    /// Change PIN: done.
    PIN_CHANGED => "pin-changed",
    /// The top bar while offline, with the copy's time (sketch 1A).
    OFFLINE_TAG => "offline-tag",
    /// The top bar while offline, before the copy has ever been pulled.
    OFFLINE_TAG_NO_TIME => "offline-tag-no-time",
    /// The OFFLINE tag's tooltip, with the copy's time.
    OFFLINE_TAG_NOTE => "offline-tag-note",
    /// Beside a form's buttons while offline (sketch 3A).
    OFFLINE_SAVING_NOTE => "offline-saving-note",
    /// The tooltip on a dimmed button that would start a change while offline.
    OFFLINE_NEEDS_SERVER => "offline-needs-server",
    /// After the PIN, while the desktop tries the server before opening its copy.
    CONNECTING_TITLE => "connecting-title",
    /// Below it, with the seconds left before the copy opens offline.
    CONNECTING_OFFLINE_IN => "connecting-offline-in",
    /// Opens the copy offline without waiting.
    CONNECTING_OFFLINE_NOW => "connecting-offline-now",
    /// Diagnostics: the copy's section (sketch 2B).
    COPY_HEADING => "copy-heading",
    /// Diagnostics: the copy's status.
    COPY_STATUS => "copy-status",
    /// Diagnostics: the last pull.
    COPY_LAST_PULL => "copy-last-pull",
    /// Diagnostics: the records in the copy.
    COPY_RECORDS => "copy-records",
    /// Diagnostics: the copy's size on disk.
    COPY_SIZE => "copy-size",
    /// Diagnostics: the copy's folder.
    COPY_FOLDER => "copy-folder",
    /// Diagnostics: pull now.
    COPY_SYNC_NOW => "copy-sync-now",
    /// The copy's status: none open.
    COPY_CLOSED => "copy-closed",
    /// The copy's status: downloading, with progress.
    COPY_DOWNLOADING => "copy-downloading",
    /// The copy's status: up to date.
    COPY_UP_TO_DATE => "copy-up-to-date",
    /// The copy's status: offline.
    COPY_OFFLINE => "copy-offline",
    /// The copy's status: another schema version.
    COPY_OTHER_SCHEMA => "copy-other-schema",
    /// The copy's status: the server isn't well (7c).
    COPY_UNWELL => "copy-unwell",
    /// The top bar while protecting the copy (sketch 1A).
    PROTECTED_TAG => "protected-tag",
    /// Why: another database.
    PROTECTED_SERVER_CHANGED => "protected-server-changed",
    /// Why: gone back in time.
    PROTECTED_WENT_BACK => "protected-went-back",
    /// Why: forgotten.
    PROTECTED_FORGOTTEN => "protected-forgotten",
    /// Why: a big delete.
    PROTECTED_PULL_HELD => "protected-pull-held",
    /// Opens the choices.
    PROTECTED_DETAILS => "protected-details",
    /// The choices' title.
    PROTECTED_TITLE => "protected-title",
    /// Stays protected.
    PROTECTED_KEEP => "protected-keep",
    /// Follows the server as it is now.
    PROTECTED_USE_SERVER => "protected-use-server",
    /// What using it does.
    PROTECTED_USE_SERVER_NOTE => "protected-use-server-note",
    /// Opens the rebuild (3B).
    PROTECTED_REBUILD => "protected-rebuild",
    /// The sign-in card, forgotten.
    PROTECTED_SIGN_IN_NOTE => "protected-sign-in-note",
    /// Deletes it.
    PROTECTED_DELETE_COPY => "protected-delete-copy",
    /// Confirms the delete.
    PROTECTED_DELETE_CONFIRM => "protected-delete-confirm",
    /// 2A's title.
    HELD_TITLE => "held-title",
    /// 2A: one vehicle's share.
    HELD_VEHICLE => "held-vehicle",
    /// 2A's advice.
    HELD_NOTE => "held-note",
    /// 2A: stays protected.
    HELD_KEEP => "held-keep",
    /// 2A: applies the deletes.
    HELD_APPLY => "held-apply",
    /// 2A's note.
    HELD_APPLY_NOTE => "held-apply-note",
    /// 3B's title.
    REBUILD_TITLE => "rebuild-title",
    /// 3B check.
    REBUILD_CHECK_COMPLETE => "rebuild-check-complete",
    /// 3B check.
    REBUILD_CHECK_NOTHING_WAITING => "rebuild-check-nothing-waiting",
    /// 3B check.
    REBUILD_CHECK_FRESH => "rebuild-check-fresh",
    /// 3B: what happens.
    REBUILD_WHAT_RECORDS => "rebuild-what-records",
    /// 3B: what happens.
    REBUILD_WHAT_PASSWORDS => "rebuild-what-passwords",
    /// 3B: what happens.
    REBUILD_WHAT_DEVICES => "rebuild-what-devices",
    /// 3B: what happens.
    REBUILD_WHAT_PHOTOS => "rebuild-what-photos",
    /// 3B field.
    REBUILD_CODE => "rebuild-code",
    /// 3B field.
    REBUILD_PASSWORD => "rebuild-password",
    /// 3B's button.
    REBUILD_BUTTON => "rebuild-button",
    /// 3B busy.
    REBUILD_BUSY => "rebuild-busy",
    /// 3B step.
    REBUILD_NEXT => "rebuild-next",
    /// 3B step.
    REBUILD_BACK => "rebuild-back",
    /// 3B done.
    REBUILD_DONE => "rebuild-done",
    /// 3B done: passwords.
    REBUILD_PASSWORDS => "rebuild-passwords",
    /// 3B done: left out.
    REBUILD_LEFT_OUT => "rebuild-left-out",
    /// 3B done, but the files aren't settled yet.
    REBUILD_UNSETTLED => "rebuild-unsettled",
    /// Settling a rebuild's files.
    REBUILD_SETTLE => "rebuild-settle",
    /// Settling failed again.
    REBUILD_SETTLE_FAILED => "rebuild-settle-failed",
    /// 3B problem.
    REBUILD_WRONG_CODE => "rebuild-wrong-code",
    /// 3B problem.
    REBUILD_NOT_FRESH => "rebuild-not-fresh",
    /// 3B problem.
    REBUILD_NOT_ALLOWED => "rebuild-not-allowed",
    /// 3B problem.
    REBUILD_NOT_READY => "rebuild-not-ready",
    /// 3B problem.
    REBUILD_FAILED => "rebuild-failed",
    /// The setup card.
    REBUILD_OFFER => "rebuild-offer",
    /// Diagnostics.
    SNAPSHOTS_HEADING => "snapshots-heading",
    /// Diagnostics.
    SNAPSHOT_RESTORE => "snapshot-restore",
    /// Diagnostics.
    SNAPSHOT_RESTORE_CONFIRM => "snapshot-restore-confirm",
    /// Diagnostics.
    SNAPSHOT_NONE => "snapshot-none",
    /// Diagnostics.
    SNAPSHOT_TAKE => "snapshot-take",
    /// Messages, this computer's.
    SYNC_UNWELL_TITLE => "sync-unwell-title",
    /// Messages, this computer's.
    SYNC_UNWELL_BODY => "sync-unwell-body",
    /// The top bar: changes waiting to be sent (sketch 1A).
    OUTBOX_CHIP => "outbox-chip",
    /// The chip's tooltip, with the oldest's time.
    OUTBOX_CHIP_NOTE => "outbox-chip-note",
    /// Messages: changes waiting too long (24 hours, or 100).
    OUTBOX_LONG_TITLE => "outbox-long-title",
    /// Its text.
    OUTBOX_LONG_BODY => "outbox-long-body",
    /// Messages: the server stopped taking this desktop's changes.
    OUTBOX_STOPPED_TITLE => "outbox-stopped-title",
    /// Why: the app is too old.
    OUTBOX_STOPPED_APP => "outbox-stopped-app",
    /// Why: the server is too old.
    OUTBOX_STOPPED_SERVER => "outbox-stopped-server",
    /// Why: the clock is ahead.
    OUTBOX_STOPPED_CLOCK => "outbox-stopped-clock",
    /// Why: the server can't take changes now.
    OUTBOX_STOPPED_BUSY => "outbox-stopped-busy",
    /// Messages: a change the server refused (sketch 2A).
    REFUSED_TITLE => "refused-title",
    /// When it was made.
    REFUSED_MADE => "refused-made",
    /// Opens it again in its form.
    REFUSED_OPEN => "refused-open",
    /// Drops it.
    REFUSED_DISCARD => "refused-discard",
    /// A change: an event logged.
    CHANGE_EVENT => "change-event",
    /// A change: an event edited.
    CHANGE_EVENT_EDIT => "change-event-edit",
    /// A change: an event finalized.
    CHANGE_EVENT_FINALIZE => "change-event-finalize",
    /// A change: a job finished.
    CHANGE_EVENT_FINISH => "change-event-finish",
    /// A change: a draft deleted.
    CHANGE_EVENT_DELETE => "change-event-delete",
    /// A change: a correction.
    CHANGE_EVENT_CORRECT => "change-event-correct",
    /// A change: a squawk opened.
    CHANGE_SQUAWK => "change-squawk",
    /// A change: a squawk edited.
    CHANGE_SQUAWK_EDIT => "change-squawk-edit",
    /// A change: a squawk removed.
    CHANGE_SQUAWK_DELETE => "change-squawk-delete",
    /// A change: the person's settings.
    CHANGE_PREFERENCES => "change-preferences",
    /// A change: a saved place added.
    CHANGE_PLACE => "change-place",
    /// A change: a saved place edited.
    CHANGE_PLACE_EDIT => "change-place-edit",
    /// A change: a saved place removed.
    CHANGE_PLACE_DELETE => "change-place-delete",
    /// A change: the Garage order.
    CHANGE_GARAGE_ORDER => "change-garage-order",
    /// A change: the pinned vehicles.
    CHANGE_GARAGE_PINS => "change-garage-pins",
    /// A change: a photo or document added.
    CHANGE_ATTACHMENT_ADD => "change-attachment-add",
    /// A change: a photo or document moved between tasks.
    CHANGE_ATTACHMENT_MOVE => "change-attachment-move",
    /// A change: a photo or document removed.
    CHANGE_ATTACHMENT_REMOVE => "change-attachment-remove",
    /// Signing out with changes not sent (sketch 3B).
    SIGN_OUT_WAITING_TITLE => "sign-out-waiting-title",
    /// Why it matters.
    SIGN_OUT_WAITING_BODY => "sign-out-waiting-body",
    /// A refused change in the list.
    SIGN_OUT_NOT_SAVED => "sign-out-not-saved",
    /// The rest of a long list.
    SIGN_OUT_AND_MORE => "sign-out-and-more",
    /// Sends them, then signs out.
    SIGN_OUT_SEND_NOW => "sign-out-send-now",
    /// Signs out, losing them.
    SIGN_OUT_ANYWAY => "sign-out-anyway",
    /// Diagnostics: changes waiting.
    COPY_WAITING => "copy-waiting",
    /// Diagnostics: refused changes.
    COPY_REFUSED => "copy-refused",
    /// Diagnostics: the oldest waiting.
    COPY_OLDEST => "copy-oldest",
    /// Diagnostics: why sending stopped.
    COPY_SENDING => "copy-sending",
    /// The photos limit: 1 GB.
    PHOTO_LIMIT_1_GB => "photo-limit-1-gb",
    /// The photos limit: 2 GB.
    PHOTO_LIMIT_2_GB => "photo-limit-2-gb",
    /// The photos limit: 5 GB.
    PHOTO_LIMIT_5_GB => "photo-limit-5-gb",
    /// The photos limit: 10 GB.
    PHOTO_LIMIT_10_GB => "photo-limit-10-gb",
    /// The photos limit: none.
    PHOTO_LIMIT_NONE => "photo-limit-none",
    /// Offline, a photo whose full size isn't here: its thumbnail, enlarged (sketch 1A).
    PHOTO_PREVIEW_NOTE => "photo-preview-note",
    /// Offline, a file that isn't here at all.
    FILE_NOT_HERE => "file-not-here",
    /// A photo added on this computer, not yet uploaded (sketch 2A).
    UPLOAD_WAITING => "upload-waiting",
    /// Diagnostics: this computer's files (sketch 3B).
    COPY_FILES => "copy-files",
    /// Diagnostics: how many files, and their size.
    COPY_FILES_VALUE => "copy-files-value",
    /// Diagnostics: the photos kept.
    COPY_PHOTOS_KEPT => "copy-photos-kept",
    /// Diagnostics: the photos' size, of the limit.
    COPY_PHOTOS_KEPT_VALUE => "copy-photos-kept-value",
    /// Diagnostics: the limit's setting.
    COPY_PHOTO_LIMIT => "copy-photo-limit",
    /// The copy's status: a failure.
    COPY_FAILED => "copy-failed",
    /// Diagnostics: never pulled.
    COPY_NEVER => "copy-never",
    /// Setting: distance unit.
    SETTING_DISTANCE => "setting-distance",
    /// Setting: fuel volume unit.
    SETTING_VOLUME => "setting-volume",
    /// Setting: fuel economy unit.
    SETTING_ECONOMY => "setting-economy",
    /// Setting: pressure unit.
    SETTING_PRESSURE => "setting-pressure",
    /// Setting: date format.
    SETTING_DATE_FORMAT => "setting-date-format",
    /// Setting: default currency.
    SETTING_CURRENCY => "setting-currency",
    /// Setting: language.
    SETTING_LANGUAGE => "setting-language",
    /// Choice: miles.
    UNIT_MILES => "unit-miles",
    /// Choice: kilometers.
    UNIT_KILOMETERS => "unit-kilometers",
    /// Choice: US gallons.
    UNIT_US_GALLONS => "unit-us-gallons",
    /// Choice: imperial gallons.
    UNIT_IMPERIAL_GALLONS => "unit-imperial-gallons",
    /// Choice: liters.
    UNIT_LITERS => "unit-liters",
    /// Choice: miles per US gallon.
    UNIT_MPG_US => "unit-mpg-us",
    /// Choice: miles per imperial gallon.
    UNIT_MPG_UK => "unit-mpg-uk",
    /// Choice: liters per 100 km.
    UNIT_L_PER_100_KM => "unit-l-per-100-km",
    /// Choice: kilometers per liter.
    UNIT_KM_PER_L => "unit-km-per-l",
    /// Choice: psi.
    UNIT_PSI => "unit-psi",
    /// Choice: kilopascals.
    UNIT_KPA => "unit-kpa",
    /// Choice: bar.
    UNIT_BAR => "unit-bar",
    /// Date format choice, shown as a sample.
    DATE_SAMPLE_DAY_MONTH_NAME_YEAR => "date-sample-day-month-name-year",
    /// Date format choice, shown as a sample.
    DATE_SAMPLE_MONTH_DAY_YEAR => "date-sample-month-day-year",
    /// Date format choice, shown as a sample.
    DATE_SAMPLE_DAY_MONTH_YEAR => "date-sample-day-month-year",
    /// Date format choice, shown as a sample.
    DATE_SAMPLE_YEAR_MONTH_DAY => "date-sample-year-month-day",
    /// Choice: English (United States).
    LANGUAGE_ENGLISH_US => "language-english-us",
    /// Settings: the sign-in section heading.
    SETTINGS_SIGN_IN => "settings-sign-in",
    /// Setting: when the app signs out by itself.
    SETTING_IDLE_SIGN_OUT => "setting-idle-sign-out",
    /// Idle sign-out choice: 1 hour.
    IDLE_SIGN_OUT_ONE_HOUR => "idle-sign-out-one-hour",
    /// Idle sign-out choice: 4 hours.
    IDLE_SIGN_OUT_FOUR_HOURS => "idle-sign-out-four-hours",
    /// Idle sign-out choice: 8 hours.
    IDLE_SIGN_OUT_EIGHT_HOURS => "idle-sign-out-eight-hours",
    /// Idle sign-out choice: 24 hours.
    IDLE_SIGN_OUT_TWENTY_FOUR_HOURS => "idle-sign-out-twenty-four-hours",
    /// Idle sign-out choice: never.
    IDLE_SIGN_OUT_NEVER => "idle-sign-out-never",
    /// Notice: the app left Admin mode after 15 idle minutes.
    IDLE_ADMIN_ENDED => "idle-admin-ended",
    /// Notice on the sign-in card: signed out after `$hours` idle hours.
    IDLE_SIGNED_OUT => "idle-signed-out",
    /// A notice's dismiss button.
    NOTICE_DISMISS => "notice-dismiss",
    /// Message title: the nightly snapshot failed.
    INBOX_SNAPSHOT_FAILED => "inbox-snapshot-failed",
    /// Message title: the nightly snapshot was skipped.
    INBOX_SNAPSHOT_SKIPPED => "inbox-snapshot-skipped",
    /// Message title: the hourly database check failed.
    INBOX_QUICK_CHECK_FAILED => "inbox-quick-check-failed",
    /// Message title: a job this build doesn't know by name failed.
    INBOX_JOB_FAILED => "inbox-job-failed",
    /// Message title: a job this build doesn't know by name was skipped.
    INBOX_JOB_SKIPPED => "inbox-job-skipped",
    /// Message text for a job this build doesn't know by name.
    INBOX_JOB_BODY => "inbox-job-body",
    /// Message text for a failed or skipped nightly snapshot.
    INBOX_SNAPSHOT_BODY => "inbox-snapshot-body",
    /// Message text for a failed hourly database check.
    INBOX_QUICK_CHECK_BODY => "inbox-quick-check-body",
    /// Message title: the server is refusing changes.
    INBOX_SERVER_UNHEALTHY => "inbox-server-unhealthy",
    /// Inbox title: the server couldn't open its place data (#059).
    INBOX_PLACE_LOOKUP_UNAVAILABLE => "inbox-place-lookup-unavailable",
    /// Inbox text: place lookup unavailable, and what still works.
    INBOX_PLACE_LOOKUP_BODY => "inbox-place-lookup-body",
    /// Message text: the database couldn't be opened.
    INBOX_DATABASE_UNAVAILABLE => "inbox-database-unavailable",
    /// Message text: the integrity check found problems.
    INBOX_INTEGRITY_CHECK_FAILED => "inbox-integrity-check-failed",
    /// Message button: open Diagnostics.
    INBOX_OPEN_DIAGNOSTICS => "inbox-open-diagnostics",
    /// Messages filter: everything.
    MESSAGES_FILTER_ALL => "messages-filter-all",
    /// Severity word: urgent.
    MESSAGES_SEVERITY_URGENT => "messages-severity-urgent",
    /// Severity word: warning.
    MESSAGES_SEVERITY_WARNING => "messages-severity-warning",
    /// Severity word: info.
    MESSAGES_SEVERITY_INFO => "messages-severity-info",
    /// Messages filter: urgent only.
    MESSAGES_FILTER_URGENT => "messages-filter-urgent",
    /// Messages filter: warnings only.
    MESSAGES_FILTER_WARNING => "messages-filter-warning",
    /// Messages filter: info only.
    MESSAGES_FILTER_INFO => "messages-filter-info",
    /// How many messages are unread (`$count`).
    MESSAGES_UNREAD => "messages-unread",
    /// Messages: nothing chosen yet.
    MESSAGES_SELECT_HINT => "messages-select-hint",
    /// Messages: there are none.
    MESSAGES_EMPTY => "messages-empty",
    /// Messages on phones: back to the list.
    MESSAGES_BACK => "messages-back",
    /// Messages: the technical details heading (Admin mode).
    MESSAGES_DETAILS => "messages-details",
    /// Messages: the dismiss button.
    MESSAGES_DISMISS => "messages-dismiss",
    /// A time shown in UTC (`$time`).
    MESSAGES_TIME_UTC => "messages-time-utc",
    /// The urgent banner's label.
    URGENT_BANNER_LABEL => "urgent-banner-label",
    /// The urgent banner's link to the message.
    URGENT_BANNER_VIEW => "urgent-banner-view",
    /// Notice on the sign-in card: signed out after `$minutes` idle minutes (test timers).
    IDLE_SIGNED_OUT_MINUTES => "idle-signed-out-minutes",
    /// The top bar's tag while test timers are on (`$minutes`).
    TEST_TIMERS_TAG => "test-timers-tag",
    /// A sign-out choice with its test length (`$label`, `$minutes`).
    IDLE_SIGN_OUT_TEST => "idle-sign-out-test",
    /// Notes longer than the limit.
    NOTES_TOO_LONG => "notes-too-long",
    /// A group with no name.
    GROUP_NAME_EMPTY => "group-name-empty",
    /// A group name longer than the limit.
    GROUP_NAME_TOO_LONG => "group-name-too-long",
    /// A vehicle with no name.
    ASSET_NAME_EMPTY => "asset-name-empty",
    /// A vehicle name longer than the limit.
    ASSET_NAME_TOO_LONG => "asset-name-too-long",
    /// Make, model, colour, or an identifier longer than the limit.
    ASSET_TEXT_TOO_LONG => "asset-text-too-long",
    /// A model year outside the plausible range.
    ASSET_YEAR_OUT_OF_RANGE => "asset-year-out-of-range",
    /// An identifier with no value.
    ASSET_IDENTIFIER_EMPTY => "asset-identifier-empty",
    /// More identifiers than allowed.
    ASSET_TOO_MANY_IDENTIFIERS => "asset-too-many-identifiers",
    /// Error: In service since isn't a date, or is after today (#090).
    ASSET_BAD_IN_SERVICE => "asset-bad-in-service",
    /// Label: when the vehicle went into service (#090).
    FIELD_IN_SERVICE => "field-in-service",
    /// Label: the same, on the form.
    FIELD_IN_SERVICE_OPTIONAL => "field-in-service-optional",
    /// Checkbox: the in-service date is an estimate.
    FIELD_IN_SERVICE_ESTIMATED => "field-in-service-estimated",
    /// What In service since is for.
    FIELD_IN_SERVICE_NOTE => "field-in-service-note",
    /// An estimated in-service date (`$date`).
    SETUP_IN_SERVICE_ESTIMATED => "setup-in-service-estimated",
    /// A chained rule (`$first`, `$every`), e.g. "First at 100,000 mi, then every 50,000 mi".
    SCHEDULE_FIRST_THEN => "schedule-first-then",
    /// Checkbox: a rule's different first interval.
    SCHEDULE_FIRST_DIFFERENT => "schedule-first-different",
    /// Label before a first interval's box.
    SCHEDULE_FIRST_AT_LABEL => "schedule-first-at-label",
    /// After a meter rule's first interval (`$unit`).
    SCHEDULE_FIRST_FROM_ZERO => "schedule-first-from-zero",
    /// After a calendar rule's first interval (`$unit`).
    SCHEDULE_FIRST_FROM_START => "schedule-first-from-start",
    /// Event kind: a fuel-up.
    EVENT_KIND_FUEL => "event-kind-fuel",
    /// Event kind: a reading.
    EVENT_KIND_READING => "event-kind-reading",
    /// Event kind: maintenance.
    EVENT_KIND_MAINTENANCE => "event-kind-maintenance",
    /// Event kind: a repair.
    EVENT_KIND_REPAIR => "event-kind-repair",
    /// Meter unit: hours.
    UNIT_HOURS => "unit-hours",
    /// What's due: not near yet.
    DUE_OK => "due-ok",
    /// What's due: yellow.
    DUE_COMING_UP => "due-coming-up",
    /// What's due: orange.
    DUE_SOON => "due-soon",
    /// What's due: red.
    DUE_VERY_SOON => "due-very-soon",
    /// What's due: past it.
    DUE_OVERDUE => "due-overdue",
    /// Due warnings that don't make sense.
    DUE_BAD_WARNINGS => "due-bad-warnings",
    /// "Last done before these records" that doesn't make sense.
    REQUIREMENT_BAD_BEFORE_RECORDS => "requirement-bad-before-records",
    /// Garage sort: the most urgent first.
    SORT_MOST_URGENT => "sort-most-urgent",
    /// What's left on a meter rule; takes `amount` ("310 mi").
    DUE_IN => "due-in",
    /// How far past a meter rule; takes `amount`.
    DUE_OVER_BY => "due-over-by",
    /// What's left on another meter; takes `meter` and `amount`.
    DUE_TO_GO => "due-to-go",
    /// How far past on another meter; takes `meter` and `amount`.
    DUE_METER_OVER => "due-meter-over",
    /// A date still to come; takes `date`.
    DUE_BY => "due-by",
    /// A date gone by; takes `date`.
    DUE_WAS => "due-was",
    /// A projected date, an estimate; takes `date`.
    DUE_ABOUT => "due-about",
    /// Between two rules' "what's left".
    DUE_OR => "due-or",
    /// Never done, and no "last done before these records".
    DUE_NOT_DONE_YET => "due-not-done-yet",
    /// Warnings in words; takes `interval` ("20 / 10 / 5") and `days` ("60 / 30 / 14").
    DUE_WARNINGS_TEXT => "due-warnings-text",
    /// Requirement dialog: "Last done before these records".
    DUE_BEFORE_RECORDS => "due-before-records",
    /// Requirement dialog: that date.
    DUE_BEFORE_DATE => "due-before-date",
    /// The warnings' label.
    DUE_WARN_ME => "due-warn-me",
    /// The household's warnings, folded; takes `warnings`.
    DUE_HOUSEHOLD_DEFAULT => "due-household-default",
    /// The household's day warnings, folded; takes `days` ("60 / 30 / 14").
    DUE_HOUSEHOLD_DAYS => "due-household-days",
    /// Open the warnings to change them.
    DUE_CHANGE => "due-change",
    /// Back to the household's warnings.
    DUE_USE_HOUSEHOLD => "due-use-household",
    /// The interval steps' label.
    DUE_PERCENT_LEFT => "due-percent-left",
    /// The day steps' label.
    DUE_DAYS_BEFORE => "due-days-before",
    /// After a percentage step.
    DUE_PERCENT => "due-percent",
    /// After a day step.
    DUE_DAYS => "due-days",
    /// A job's task: reset a meter at the end; takes `meter` and `value` ("100 %").
    WORK_RESET_METER => "work-reset-meter",
    /// Settings: when things come due.
    SETTING_DUE_WARNINGS => "setting-due-warnings",
    /// Settings, You tab: the household's Admin sets them.
    SETTING_DUE_WARNINGS_HOUSEHOLD => "setting-due-warnings-household",
    /// Settings: back to the built-in warnings.
    DUE_BUILT_IN => "due-built-in",
    /// Meter unit: percent.
    UNIT_PERCENT => "unit-percent",
    /// A label with nothing in it.
    LABEL_EMPTY => "label-empty",
    /// A label longer than the limit.
    LABEL_TOO_LONG => "label-too-long",
    /// A meter unit that doesn't fit its dimension.
    METER_WRONG_UNIT => "meter-wrong-unit",
    /// Too many decimal places on a meter.
    METER_TOO_PRECISE => "meter-too-precise",
    /// A meter's reset value below zero.
    METER_NEGATIVE_RESET => "meter-negative-reset",
    /// A resettable distance meter that fuel-ups require.
    METER_RESETTABLE_FUEL => "meter-resettable-fuel",
    /// A meter's direction changed after it has readings.
    METER_DIRECTION_FIXED => "meter-direction-fixed",
    /// A meter's direction: counts up.
    METER_COUNTS_UP => "meter-counts-up",
    /// A meter's direction: counts down.
    METER_COUNTS_DOWN => "meter-counts-down",
    /// Meter dialog: which way it counts.
    METER_COUNTS => "meter-counts",
    /// Meter dialog: a note on counting down.
    METER_COUNTS_NOTE => "meter-counts-note",
    /// Meter dialog: the meter can be reset.
    METER_RESETTABLE => "meter-resettable",
    /// Meter dialog: before the reset value ("to 100 %").
    METER_RESET_TO => "meter-reset-to",
    /// Meter dialog: a note on resetting.
    METER_RESET_NOTE => "meter-reset-note",
    /// A meter's summary: it counts down.
    METER_SUMMARY_DOWN => "meter-summary-down",
    /// A meter's summary: what a reset sets it to; takes `value` ("100 %").
    METER_SUMMARY_RESETS => "meter-summary-resets",
    /// Too many decimal places on a number field.
    FIELD_TOO_MANY_DECIMALS => "field-too-many-decimals",
    /// A choice list with no choices or too many.
    FIELD_BAD_CHOICES => "field-bad-choices",
    /// A range that doesn't fit its field.
    FIELD_BAD_RANGE => "field-bad-range",
    /// Removing a group that still has vehicles.
    GROUP_NOT_EMPTY => "group-not-empty",
    /// Removing the last group.
    GROUP_LAST => "group-last",
    /// The typed name doesn't match the vehicle's.
    NAME_MISMATCH => "name-mismatch",
    /// The default group's name, made with the server.
    GROUP_DEFAULT_NAME => "group-default-name",
    /// Sidebar and title: every group's vehicles.
    NAV_ALL_VEHICLES => "nav-all-vehicles",
    /// Button: add a vehicle.
    VEHICLES_ADD => "vehicles-add",
    /// The sort menu's label (for screen readers).
    VEHICLES_SORT_LABEL => "vehicles-sort-label",
    /// Sort choice: newest activity.
    SORT_NEWEST_ACTIVITY => "sort-newest-activity",
    /// Sort choice: by name.
    SORT_NAME => "sort-name",
    /// Sort choice: the person's own order.
    SORT_CUSTOM => "sort-custom",
    /// Button: arrange the custom order.
    VEHICLES_ARRANGE => "vehicles-arrange",
    /// Button: finish arranging.
    VEHICLES_ARRANGE_DONE => "vehicles-arrange-done",
    /// A Garage card's ⋯ menu (`$name`, the vehicle's).
    VEHICLES_CARD_MENU => "vehicles-card-menu",
    /// A Garage card's menu item: open the vehicle.
    VEHICLES_OPEN => "vehicles-open",
    /// A Garage card's menu item, and Arrange mode's button: pin the vehicle (#090).
    VEHICLES_PIN => "vehicles-pin",
    /// A Garage card's menu item, and Arrange mode's button: unpin the vehicle.
    VEHICLES_UNPIN => "vehicles-unpin",
    /// Said for the 📌 before a pinned vehicle's name.
    VEHICLES_PINNED => "vehicles-pinned",
    /// Button: show archived vehicles (`$count`).
    VEHICLES_SHOW_ARCHIVED => "vehicles-show-archived",
    /// Button: hide archived vehicles.
    VEHICLES_HIDE_ARCHIVED => "vehicles-hide-archived",
    /// How many vehicles a group has (`$count`).
    VEHICLES_COUNT => "vehicles-count",
    /// No vehicles at all.
    VEHICLES_EMPTY => "vehicles-empty",
    /// No vehicles: how to add one.
    VEHICLES_EMPTY_ADMIN => "vehicles-empty-admin",
    /// A group with no vehicles.
    VEHICLES_EMPTY_GROUP => "vehicles-empty-group",
    /// The phone's group menu label.
    VEHICLES_GROUP_MENU => "vehicles-group-menu",
    /// Arranging: move a vehicle up.
    VEHICLES_MOVE_UP => "vehicles-move-up",
    /// Arranging: move a vehicle down.
    VEHICLES_MOVE_DOWN => "vehicles-move-down",
    /// The add-vehicle dialog's title.
    ADD_VEHICLE_TITLE => "add-vehicle-title",
    /// Add vehicle, step 1: pick a kind.
    ADD_VEHICLE_KIND => "add-vehicle-kind",
    /// Add vehicle: the add button.
    ADD_VEHICLE_ADD => "add-vehicle-add",
    /// Add vehicle: while adding.
    ADD_VEHICLE_ADDING => "add-vehicle-adding",
    /// Field: the vehicle's name.
    ADD_VEHICLE_NAME => "add-vehicle-name",
    /// Add vehicle: what it starts with.
    ADD_VEHICLE_NOTE => "add-vehicle-note",
    /// Field: make.
    FIELD_MAKE => "field-make",
    /// Field: model.
    FIELD_MODEL => "field-model",
    /// Field: model year.
    FIELD_YEAR => "field-year",
    /// Field: colour.
    FIELD_COLOUR => "field-colour",
    /// Field: group.
    FIELD_GROUP => "field-group",
    /// Lifecycle status: in service.
    STATUS_IN_SERVICE => "status-in-service",
    /// Lifecycle status: spare.
    STATUS_SPARE => "status-spare",
    /// Lifecycle status: out for service.
    STATUS_OUT_FOR_SERVICE => "status-out-for-service",
    /// Lifecycle status: retired.
    STATUS_RETIRED => "status-retired",
    /// Lifecycle status: disposed.
    STATUS_DISPOSED => "status-disposed",
    /// A vehicle action the person's role or mode doesn't allow.
    VEHICLES_NOT_ALLOWED => "vehicles-not-allowed",
    /// Profile name: car. Used by profile files (data), so code rarely names it.
    PROFILE_CAR => "profile-car",
    /// Profile name: truck. Used by profile files (data), so code rarely names it.
    PROFILE_TRUCK => "profile-truck",
    /// Profile name: motorcycle. Used by profile files (data), so code rarely names it.
    PROFILE_MOTORCYCLE => "profile-motorcycle",
    /// Profile name: trailer. Used by profile files (data), so code rarely names it.
    PROFILE_TRAILER => "profile-trailer",
    /// Profile name: generator. Used by profile files (data), so code rarely names it.
    PROFILE_GENERATOR => "profile-generator",
    /// Profile name: other equipment. Used by profile files (data), so code rarely names it.
    PROFILE_OTHER_EQUIPMENT => "profile-other-equipment",
    /// Identifier: VIN. Used by profile files (data), so code rarely names it.
    IDENTIFIER_VIN => "identifier-vin",
    /// Identifier: license plate. Used by profile files (data), so code rarely names it.
    IDENTIFIER_PLATE => "identifier-plate",
    /// Identifier: serial number. Used by profile files (data), so code rarely names it.
    IDENTIFIER_SERIAL => "identifier-serial",
    /// Expected document: title. Used by profile files (data), so code rarely names it.
    DOCUMENT_TITLE => "document-title",
    /// Expected document: registration. Used by profile files (data), so code rarely names it.
    DOCUMENT_REGISTRATION => "document-registration",
    /// Expected document: insurance. Used by profile files (data), so code rarely names it.
    DOCUMENT_INSURANCE => "document-insurance",
    /// A profile's meter: the odometer. Used by profile files (data), so code rarely names it.
    METER_ODOMETER => "meter-odometer",
    /// A profile's meter: run hours. Used by profile files (data), so code rarely names it.
    METER_RUN_HOURS => "meter-run-hours",
    /// A profile's custom field: trip time. Used by profile files (data), so code rarely names it.
    FIELD_TRIP_TIME => "field-trip-time",
    /// A profile's custom field: trip EV distance. Used by profile files (data), so code rarely names it.
    FIELD_TRIP_EV_DISTANCE => "field-trip-ev-distance",
    /// The catalogue's data (#090): "Trip distance". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TRIP_DISTANCE => "field-trip-distance",
    /// The catalogue's data (#090): "Trip average speed". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TRIP_AVERAGE_SPEED => "field-trip-average-speed",
    /// The catalogue's data (#090): "Trip fuel economy". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TRIP_FUEL_ECONOMY => "field-trip-fuel-economy",
    /// The catalogue's data (#090): "Trip fuel used". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TRIP_FUEL_USED => "field-trip-fuel-used",
    /// The catalogue's data (#090): "Trip EV share". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TRIP_EV_SHARE => "field-trip-ev-share",
    /// The catalogue's data (#090): "Trip EV time". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TRIP_EV_TIME => "field-trip-ev-time",
    /// The catalogue's data (#090): "Idle time". Used by `catalogue.ron`, so code rarely names it.
    FIELD_IDLE_TIME => "field-idle-time",
    /// The catalogue's data (#090): "Engine run time". Used by `catalogue.ron`, so code rarely names it.
    FIELD_ENGINE_RUN_TIME => "field-engine-run-time",
    /// The catalogue's data (#090): "Oil life %". Used by `catalogue.ron`, so code rarely names it.
    FIELD_OIL_LIFE => "field-oil-life",
    /// The catalogue's data (#090): "DEF level %". Used by `catalogue.ron`, so code rarely names it.
    FIELD_DEF_LEVEL => "field-def-level",
    /// The catalogue's data (#090): "Tire pressure". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TIRE_PRESSURE => "field-tire-pressure",
    /// The catalogue's data (#090): "Tread depth". Used by `catalogue.ron`, so code rarely names it.
    FIELD_TREAD_DEPTH => "field-tread-depth",
    /// The catalogue's data (#090): "Trip computer". Used by `catalogue.ron`, so code rarely names it.
    CATALOGUE_SET_TRIP_COMPUTER => "catalogue-set-trip-computer",
    /// The catalogue's data (#090): "Trip computer (hybrid)". Used by `catalogue.ron`, so code rarely names it.
    CATALOGUE_SET_TRIP_COMPUTER_HYBRID => "catalogue-set-trip-computer-hybrid",
    /// The catalogue's data (#090): "Engine and idle". Used by `catalogue.ron`, so code rarely names it.
    CATALOGUE_SET_ENGINE_IDLE => "catalogue-set-engine-idle",
    /// Vehicle page: no such vehicle, or not visible.
    VEHICLE_NOT_FOUND => "vehicle-not-found",
    /// Vehicle page: back to All vehicles.
    VEHICLE_BACK_ALL => "vehicle-back-all",
    /// Vehicle page: back to its group; takes `group` (text).
    VEHICLE_BACK_GROUP => "vehicle-back-group",
    /// Vehicle page: the tab bar's accessible name.
    VEHICLE_TABS => "vehicle-tabs",
    /// Vehicle tab: Overview.
    TAB_OVERVIEW => "tab-overview",
    /// Vehicle tab: Timeline.
    TAB_TIMELINE => "tab-timeline",
    /// Vehicle tab: Maintenance.
    TAB_MAINTENANCE => "tab-maintenance",
    /// Vehicle tab: Fuel.
    TAB_FUEL => "tab-fuel",
    /// Vehicle tab: Documents.
    TAB_DOCUMENTS => "tab-documents",
    /// Vehicle tab: Setup.
    TAB_SETUP => "tab-setup",
    /// Vehicle tab without content yet; takes `milestone` (number).
    TAB_COMING => "tab-coming",
    /// Overview panel: readiness.
    PANEL_READY => "panel-ready",
    /// Overview panel: coming up (what's due, #082).
    PANEL_DUE => "panel-due",
    /// Overview: nothing comes due.
    PANEL_DUE_NONE => "panel-due-none",
    /// Overview: to the Maintenance tab.
    PANEL_DUE_SEE_ALL => "panel-due-see-all",
    /// Overview panel: open squawks.
    PANEL_SQUAWKS => "panel-squawks",
    /// Overview panel: latest fuel-ups.
    PANEL_FUEL => "panel-fuel",
    /// Overview panel and Setup section: meters.
    PANEL_METERS => "panel-meters",
    /// A vehicle with no meters.
    METERS_NONE => "meters-none",
    /// A meter's required event kinds; takes `kinds` (text, a list).
    METER_REQUIRED_FOR => "meter-required-for",
    /// A meter no event kind requires.
    METER_REQUIRED_NONE => "meter-required-none",
    /// Meter decimal places: none.
    PRECISION_0 => "precision-0",
    /// Meter decimal places: one.
    PRECISION_1 => "precision-1",
    /// Meter decimal places: two.
    PRECISION_2 => "precision-2",
    /// What a meter measures: distance.
    DIMENSION_DISTANCE => "dimension-distance",
    /// What a meter measures: duration.
    DIMENSION_DURATION => "dimension-duration",
    /// What a meter measures: a percentage.
    DIMENSION_PERCENTAGE => "dimension-percentage",
    /// Setup section: the vehicle's details.
    SETUP_DETAILS => "setup-details",
    /// Setup: open the details form.
    SETUP_EDIT_DETAILS => "setup-edit-details",
    /// Setup: the vehicle has no description.
    SETUP_NO_DESCRIPTION => "setup-no-description",
    /// Setup: add a meter.
    SETUP_ADD_METER => "setup-add-meter",
    /// Setup section: custom fields.
    SETUP_FIELDS => "setup-fields",
    /// Setup: add a custom field.
    SETUP_ADD_FIELD => "setup-add-field",
    /// Setup: a vehicle with no custom fields.
    SETUP_FIELDS_NONE => "setup-fields-none",
    /// Setup section: group, status, and deleting.
    SETUP_GROUP_STATUS => "setup-group-status",
    /// Setup: open the move dialog.
    SETUP_MOVE => "setup-move",
    /// Setup: the lifecycle status menu.
    SETUP_STATUS => "setup-status",
    /// Setup: open the delete dialog.
    SETUP_DELETE => "setup-delete",
    /// Setup: the person can look but not change anything now.
    SETUP_VIEW_ONLY => "setup-view-only",
    /// Button: edit.
    ACTION_EDIT => "action-edit",
    /// Button: remove.
    ACTION_REMOVE => "action-remove",
    /// Button: save.
    ACTION_SAVE => "action-save",
    /// Button while saving.
    ACTION_SAVING => "action-saving",
    /// Form field: a vehicle's description.
    FIELD_DESCRIPTION => "field-description",
    /// Form note: the description is a Markdown subset, shown as plain text.
    FIELD_DESCRIPTION_NOTE => "field-description-note",
    /// Dialog title: add a meter.
    METER_ADD_TITLE => "meter-add-title",
    /// Dialog title: edit a meter.
    METER_EDIT_TITLE => "meter-edit-title",
    /// Form field: a meter's name.
    FIELD_NAME => "field-name",
    /// Form field: what a meter measures.
    FIELD_MEASURES => "field-measures",
    /// Form field: a meter's unit.
    FIELD_UNIT => "field-unit",
    /// Form field: a meter's or number's decimal places.
    FIELD_PRECISION => "field-precision",
    /// Form field: a meter's description.
    FIELD_METER_DESCRIPTION => "field-meter-description",
    /// Form note: a meter's dimension is fixed.
    METER_DIMENSION_FIXED => "meter-dimension-fixed",
    /// Confirm dialog title: remove a meter or field; takes `name` (text).
    REMOVE_TITLE => "remove-title",
    /// Confirm text: removing a meter.
    METER_REMOVE_TEXT => "meter-remove-text",
    /// Confirm text: removing a custom field.
    FIELD_REMOVE_TEXT => "field-remove-text",
    /// Dialog title: add a custom field.
    FIELD_ADD_TITLE => "field-add-title",
    /// Dialog title: edit a custom field.
    FIELD_EDIT_TITLE => "field-edit-title",
    /// Form field: a custom field's label.
    FIELD_LABEL => "field-label",
    /// Form field: what a custom field holds.
    FIELD_TYPE => "field-type",
    /// Form field: a choice list's choices.
    FIELD_CHOICES => "field-choices",
    /// Form field: a custom field is on.
    FIELD_ENABLED => "field-enabled",
    /// Badge: a custom field that's turned off.
    FIELD_OFF => "field-off",
    /// Form field: a number's sensible lowest value.
    FIELD_RANGE_MIN => "field-range-min",
    /// Form field: a number's sensible highest value.
    FIELD_RANGE_MAX => "field-range-max",
    /// Form note: what a range does.
    FIELD_RANGE_NOTE => "field-range-note",
    /// Form error: a range end that isn't a number.
    FIELD_RANGE_BAD_NUMBER => "field-range-bad-number",
    /// Form field: a custom field's stable key.
    FIELD_KEY => "field-key",
    /// Form note: what a field's key is for.
    FIELD_KEY_NOTE => "field-key-note",
    /// Form note: a new field's key comes from its label.
    FIELD_KEY_LATER => "field-key-later",
    /// Form note: a custom field's type and event are fixed.
    FIELD_KIND_FIXED => "field-kind-fixed",
    /// Custom field type: text.
    KIND_TEXT => "kind-text",
    /// Custom field type: number.
    KIND_NUMBER => "kind-number",
    /// Custom field type: date.
    KIND_DATE => "kind-date",
    /// Custom field type: yes or no.
    KIND_YES_NO => "kind-yes-no",
    /// Custom field type: one of a list.
    KIND_CHOICE => "kind-choice",
    /// Custom field type: distance.
    KIND_DISTANCE => "kind-distance",
    /// Custom field type: duration.
    KIND_DURATION => "kind-duration",
    /// Custom field type: volume.
    KIND_VOLUME => "kind-volume",
    /// Custom field type: fuel economy.
    KIND_FUEL_ECONOMY => "kind-fuel-economy",
    /// Custom field kind: worked out from a formula (#087).
    KIND_CALCULATED => "kind-calculated",
    /// Custom field type: pressure (e.g. a tire's).
    KIND_PRESSURE => "kind-pressure",
    /// Custom field type: a tire's tread depth.
    KIND_TREAD_DEPTH => "kind-tread-depth",
    /// Dialog title: move a vehicle; takes `name` (text).
    MOVE_TITLE => "move-title",
    /// Form field: the group to move to.
    MOVE_TO => "move-to",
    /// Move dialog: the access changes.
    MOVE_AFFECTED => "move-affected",
    /// Move dialog: no access changes.
    MOVE_NOBODY => "move-nobody",
    /// Move dialog: one person's change; takes `name`, `before`, `after` (text).
    MOVE_CHANGE => "move-change",
    /// A person with no access to a vehicle.
    ACCESS_NONE => "access-none",
    /// Button: move the vehicle.
    MOVE_MOVE => "move-move",
    /// Button while moving.
    MOVE_MOVING => "move-moving",
    /// Move dialog: only one group exists.
    MOVE_NO_OTHER_GROUP => "move-no-other-group",
    /// Dialog title: delete a vehicle; takes `name` (text).
    DELETE_TITLE => "delete-title",
    /// Delete dialog: when to delete.
    DELETE_TEXT => "delete-text",
    /// Button: delete the vehicle.
    DELETE_DELETE => "delete-delete",
    /// Button while deleting.
    DELETE_DELETING => "delete-deleting",
    /// Navigation: the Groups screen (Admin mode).
    NAV_GROUPS => "nav-groups",
    /// A person's one role, in the list; takes `role` and `target` (text).
    USERS_ROLE_ON => "users-role-on",
    /// A person with several roles, in the list; takes `count` (number).
    USERS_ROLES_COUNT => "users-roles-count",
    /// Users: add a role on all vehicles, a group, or one vehicle.
    ROLES_ADD => "roles-add",
    /// Dialog title: add a role; takes `name` (text).
    ROLES_ADD_TITLE => "roles-add-title",
    /// Form field: what a role is on.
    ROLES_ON => "roles-on",
    /// Form field: the role.
    ROLES_ROLE => "roles-role",
    /// Button: add the role.
    ROLES_ADD_BUTTON => "roles-add-button",
    /// A role's target: a group; takes `name` (text).
    ROLES_ON_GROUP => "roles-on-group",
    /// A role's target: one vehicle; takes `name` (text).
    ROLES_ON_VEHICLE => "roles-on-vehicle",
    /// Menu heading: groups.
    ROLES_GROUPS => "roles-groups",
    /// Menu heading: vehicles.
    ROLES_VEHICLES => "roles-vehicles",
    /// A role on a group or vehicle that no longer exists.
    ROLES_REMOVED => "roles-removed",
    /// Button label (✕): remove a role.
    ROLES_REMOVE => "roles-remove",
    /// Users: a person with no roles.
    ROLES_NONE => "roles-none",
    /// Users: how roles combine.
    ROLES_NOTE => "roles-note",
    /// Groups: add a group.
    GROUPS_ADD => "groups-add",
    /// Dialog title: add a group.
    GROUPS_ADD_TITLE => "groups-add-title",
    /// Form field: a group's icon.
    GROUPS_ICON => "groups-icon",
    /// Groups: nothing chosen yet.
    GROUPS_SELECT_HINT => "groups-select-hint",
    /// Groups: the chosen group's vehicles.
    GROUPS_VEHICLES => "groups-vehicles",
    /// Groups: an empty group.
    GROUPS_NO_VEHICLES => "groups-no-vehicles",
    /// Groups: open a vehicle's page.
    GROUPS_OPEN => "groups-open",
    /// Groups: each person's access to the group.
    GROUPS_WHO => "groups-who",
    /// Who sees it: a role on all vehicles; takes `role` (text).
    GROUPS_FROM_ALL => "groups-from-all",
    /// Who sees it: a role on the group; takes `role` (text).
    GROUPS_FROM_GROUP => "groups-from-group",
    /// Who sees it: a role on one of its vehicles; takes `role` and `vehicle` (text).
    GROUPS_FROM_VEHICLE => "groups-from-vehicle",
    /// Who sees it: no role here.
    GROUPS_NO_ACCESS => "groups-no-access",
    /// Groups: delete the chosen group.
    GROUPS_DELETE => "groups-delete",
    /// Dialog title: delete a group; takes `name` (text).
    GROUPS_DELETE_TITLE => "groups-delete-title",
    /// Delete group dialog.
    GROUPS_DELETE_TEXT => "groups-delete-text",
    /// Groups: when Delete is possible.
    GROUPS_DELETE_NOTE => "groups-delete-note",
    /// Groups: how changes save.
    GROUPS_SAVES_NOTE => "groups-saves-note",
    /// Groups: a change was saved.
    GROUPS_SAVED => "groups-saved",
    /// Groups: not in Admin mode.
    GROUPS_NOT_ALLOWED => "groups-not-allowed",
    /// Groups on phones: back to the list.
    GROUPS_BACK => "groups-back",
    /// Group icon: garage.
    GROUP_ICON_GARAGE => "group-icon-garage",
    /// Group icon: hangar.
    GROUP_ICON_HANGAR => "group-icon-hangar",
    /// Group icon: boathouse.
    GROUP_ICON_BOATHOUSE => "group-icon-boathouse",
    /// Group icon: storage.
    GROUP_ICON_STORAGE => "group-icon-storage",
    /// Group icon: warehouse.
    GROUP_ICON_WAREHOUSE => "group-icon-warehouse",
    /// Group icon: shop.
    GROUP_ICON_SHOP => "group-icon-shop",
    /// Group icon: farm.
    GROUP_ICON_FARM => "group-icon-farm",
    /// Group icon: house.
    GROUP_ICON_HOUSE => "group-icon-house",
    /// Location: latitude out of range.
    LOCATION_LATITUDE_RANGE => "location-latitude-range",
    /// Location: longitude out of range.
    LOCATION_LONGITUDE_RANGE => "location-longitude-range",
    /// Location: typed coordinates aren't numbers.
    LOCATION_NOT_COORDINATES => "location-not-coordinates",
    /// Location: a saved place's radius out of range.
    LOCATION_RADIUS_RANGE => "location-radius-range",
    /// Location: no city.
    LOCATION_CITY_EMPTY => "location-city-empty",
    /// Location: no state or province.
    LOCATION_REGION_EMPTY => "location-region-empty",
    /// Location: a city or region name too long.
    LOCATION_PLACE_TOO_LONG => "location-place-too-long",
    /// Location: not a country code.
    LOCATION_COUNTRY_INVALID => "location-country-invalid",
    /// Location: not an IANA time zone name.
    LOCATION_TIME_ZONE_INVALID => "location-time-zone-invalid",
    /// Navigation: each person's saved places (#060).
    NAV_PLACES => "nav-places",
    /// Places: add a saved place.
    PLACES_ADD => "places-add",
    /// Places: what saved places are.
    PLACES_INTRO => "places-intro",
    /// Places: none yet.
    PLACES_EMPTY => "places-empty",
    /// Places: removing is safe for past events.
    PLACES_REMOVE_NOTE => "places-remove-note",
    /// A distance in meters; takes `meters` (number).
    PLACES_METERS => "places-meters",
    /// A distance in kilometers; takes `km` (number).
    PLACES_KILOMETERS => "places-kilometers",
    /// Dialog title: add a saved place.
    PLACE_ADD_TITLE => "place-add-title",
    /// Dialog title: edit a saved place.
    PLACE_EDIT_TITLE => "place-edit-title",
    /// Place dialog: the location part.
    PLACE_STEP_WHERE => "place-step-where",
    /// Place dialog: the city, state, and country part.
    PLACE_STEP_PLACE => "place-step-place",
    /// Place dialog: the name and radius part.
    PLACE_STEP_NAME => "place-step-name",
    /// Button: ask the device where it is.
    PLACE_USE_LOCATION => "place-use-location",
    /// Waiting for the device's location.
    PLACE_LOCATING => "place-locating",
    /// Button: type latitude and longitude instead.
    PLACE_TYPE_COORDINATES => "place-type-coordinates",
    /// Form field: typed or pasted coordinates.
    PLACE_COORDINATES => "place-coordinates",
    /// Form note: how to type coordinates.
    PLACE_COORDINATES_HINT => "place-coordinates-hint",
    /// Button: use the typed coordinates.
    PLACE_COORDINATES_APPLY => "place-coordinates-apply",
    /// A device location's accuracy, just taken; takes `meters` (number).
    PLACE_FIX_NOW => "place-fix-now",
    /// A device location's accuracy and age; takes `meters` and `minutes` (numbers).
    PLACE_FIX_MINUTES => "place-fix-minutes",
    /// The coordinates were typed, not from the device.
    PLACE_FIX_TYPED => "place-fix-typed",
    /// Warning: the device location is stale.
    PLACE_FIX_STALE => "place-fix-stale",
    /// Place dialog: nothing chosen yet.
    PLACE_NO_LOCATION => "place-no-location",
    /// The device location was refused.
    PLACE_LOCATION_DENIED => "place-location-denied",
    /// The device location couldn't be found.
    PLACE_LOCATION_UNAVAILABLE => "place-location-unavailable",
    /// The geocoder's suggestion; takes `place` (text).
    PLACE_SUGGESTED => "place-suggested",
    /// The suggestion's time zone and data version; takes `zone` and `version` (text).
    PLACE_SUGGESTED_DETAIL => "place-suggested-detail",
    /// The point is outside every country; takes `place` (text).
    PLACE_OFFSHORE => "place-offshore",
    /// Inside a saved place; takes `name` (text) and `meters` (number).
    PLACE_AT_SAVED => "place-at-saved",
    /// No suggestion: the server's place data is unavailable.
    PLACE_LOOKUP_UNAVAILABLE => "place-lookup-unavailable",
    /// Button: fill the place fields from the suggestion.
    PLACE_USE_SUGGESTION => "place-use-suggestion",
    /// Form field: the city.
    PLACE_CITY => "place-city",
    /// Form field: the state or province.
    PLACE_REGION => "place-region",
    /// Form field: the country.
    PLACE_COUNTRY => "place-country",
    /// Form field: a two-letter country code, when there's no country list.
    PLACE_COUNTRY_CODE => "place-country-code",
    /// Form note: the place can be typed.
    PLACE_TYPED_NOTE => "place-typed-note",
    /// Form field: the saved place's name.
    PLACE_NAME => "place-name",
    /// Form field: how close counts as being there.
    PLACE_RADIUS => "place-radius",
    /// Form error: no coordinates yet.
    PLACE_NEEDS_LOCATION => "place-needs-location",
    /// Confirm dialog title; takes `name` (text).
    PLACE_REMOVE_TITLE => "place-remove-title",
    /// Confirm dialog text: removing a place.
    PLACE_REMOVE_TEXT => "place-remove-text",
    /// Diagnostics section: the app and its data.
    ABOUT_HEADING => "about-heading",
    /// About: the app's version.
    ABOUT_APP => "about-app",
    /// About: the exact build's row (phaseplan-3.md 1c).
    ABOUT_BUILD => "about-build",
    /// About: the server's version and build, when it isn't this app's.
    ABOUT_SERVER => "about-server",
    /// About: a build not made by the image workflows.
    ABOUT_BUILD_LOCAL => "about-build-local",
    /// About: a local build with uncommitted changes.
    ABOUT_BUILD_MODIFIED => "about-build-modified",
    /// About: the place data's version.
    ABOUT_PLACE_DATA => "about-place-data",
    /// About: the server couldn't open its place data.
    ABOUT_PLACE_DATA_UNAVAILABLE => "about-place-data-unavailable",
    /// About: data credits.
    ABOUT_CREDITS => "about-credits",
    /// About: the data credits when the server doesn't give them.
    ABOUT_CREDITS_DEFAULT => "about-credits-default",
    /// Diagnostics → About: the third-party notices' row (decision #079).
    ABOUT_LICENSES => "about-licenses",
    /// Its link.
    ABOUT_LICENSES_OPEN => "about-licenses-open",
    /// The notices' dialog: what they are.
    LICENSES_INTRO => "licenses-intro",
    /// Picker: the nearby places list's heading (#061).
    PLACE_NEARBY => "place-nearby",
    /// Picker: typing is still possible.
    PLACE_NEARBY_NOTE => "place-nearby-note",
    /// A distance in kilometers, one decimal; takes `km` (text, already formatted).
    PLACE_DISTANCE_KM => "place-distance-km",
    /// A distance in miles, one decimal; takes `miles` (text, already formatted).
    PLACE_DISTANCE_MI => "place-distance-mi",
    /// Place type: a national capital.
    PLACE_KIND_CAPITAL => "place-kind-capital",
    /// Place type: a section of a bigger place.
    PLACE_KIND_DISTRICT => "place-kind-district",
    /// Place type: a small named locality.
    PLACE_KIND_LOCALITY => "place-kind-locality",
    /// Place type: 100,000 people or more.
    PLACE_KIND_CITY => "place-kind-city",
    /// Place type: 10,000 people or more.
    PLACE_KIND_TOWN => "place-kind-town",
    /// Place type: fewer than 10,000 people.
    PLACE_KIND_VILLAGE => "place-kind-village",
    /// Place role: seat of a state or province.
    PLACE_SEAT_REGION => "place-seat-region",
    /// Place role: seat of a county.
    PLACE_SEAT_COUNTY => "place-seat-county",
    /// Place role: seat of a smaller division.
    PLACE_SEAT_LOCAL => "place-seat-local",
    /// Compass: north.
    COMPASS_N => "compass-n",
    /// Compass: northeast.
    COMPASS_NE => "compass-ne",
    /// Compass: east.
    COMPASS_E => "compass-e",
    /// Compass: southeast.
    COMPASS_SE => "compass-se",
    /// Compass: south.
    COMPASS_S => "compass-s",
    /// Compass: southwest.
    COMPASS_SW => "compass-sw",
    /// Compass: west.
    COMPASS_W => "compass-w",
    /// Compass: northwest.
    COMPASS_NW => "compass-nw",
    /// Date: not a date.
    DATE_BAD_DATE => "date-bad-date",
    /// Date: not a time.
    DATE_BAD_TIME => "date-bad-time",
    /// Date: the zone isn't in the database.
    DATE_UNKNOWN_ZONE => "date-unknown-zone",
    /// Date: a multi-day event ending before it starts.
    DATE_END_BEFORE_START => "date-end-before-start",
    /// Date: outside 1900–2200.
    DATE_OUT_OF_RANGE => "date-out-of-range",
    /// Time: before noon.
    TIME_AM => "time-am",
    /// Time: noon and after.
    TIME_PM => "time-pm",
    /// A month's short name: Jan.
    MONTH_1 => "month-1",
    /// A month's short name: Feb.
    MONTH_2 => "month-2",
    /// A month's short name: Mar.
    MONTH_3 => "month-3",
    /// A month's short name: Apr.
    MONTH_4 => "month-4",
    /// A month's short name: May.
    MONTH_5 => "month-5",
    /// A month's short name: Jun.
    MONTH_6 => "month-6",
    /// A month's short name: Jul.
    MONTH_7 => "month-7",
    /// A month's short name: Aug.
    MONTH_8 => "month-8",
    /// A month's short name: Sep.
    MONTH_9 => "month-9",
    /// A month's short name: Oct.
    MONTH_10 => "month-10",
    /// A month's short name: Nov.
    MONTH_11 => "month-11",
    /// A month's short name: Dec.
    MONTH_12 => "month-12",
    /// Quantity: not a number.
    QUANTITY_NOT_A_NUMBER => "quantity-not-a-number",
    /// Quantity: negative.
    QUANTITY_NEGATIVE => "quantity-negative",
    /// Quantity: too large to store (or zero L/100 km).
    QUANTITY_TOO_LARGE => "quantity-too-large",
    /// Quantity: more decimals than allowed.
    QUANTITY_TOO_PRECISE => "quantity-too-precise",
    /// Quantity: not a duration.
    QUANTITY_NOT_A_DURATION => "quantity-not-a-duration",
    /// Unit abbreviation: miles.
    UNIT_ABBR_MI => "unit-abbr-mi",
    /// Unit abbreviation: kilometers.
    UNIT_ABBR_KM => "unit-abbr-km",
    /// Unit abbreviation: US gallons.
    UNIT_ABBR_GAL => "unit-abbr-gal",
    /// Unit abbreviation: imperial gallons.
    UNIT_ABBR_GAL_UK => "unit-abbr-gal-uk",
    /// Unit abbreviation: liters.
    UNIT_ABBR_L => "unit-abbr-l",
    /// Unit abbreviation: miles per US gallon.
    UNIT_ABBR_MPG => "unit-abbr-mpg",
    /// Unit abbreviation: miles per imperial gallon.
    UNIT_ABBR_MPG_UK => "unit-abbr-mpg-uk",
    /// Unit abbreviation: kilometers per liter.
    UNIT_ABBR_KM_PER_L => "unit-abbr-km-per-l",
    /// Unit abbreviation: liters per 100 kilometers.
    UNIT_ABBR_L_PER_100_KM => "unit-abbr-l-per-100-km",
    /// Unit abbreviation: hours.
    UNIT_ABBR_H => "unit-abbr-h",
    /// Short unit: percent.
    UNIT_ABBR_PERCENT => "unit-abbr-percent",
    /// Units: US liquid quarts.
    UNIT_ABBR_QT => "unit-abbr-qt",
    /// Units: US fluid ounces.
    UNIT_ABBR_FL_OZ => "unit-abbr-fl-oz",
    /// Units: milliliters.
    UNIT_ABBR_ML => "unit-abbr-ml",
    /// Units: foot-pounds.
    UNIT_ABBR_FT_LB => "unit-abbr-ft-lb",
    /// Units: inch-pounds.
    UNIT_ABBR_IN_LB => "unit-abbr-in-lb",
    /// Units: newton-meters.
    UNIT_ABBR_N_M => "unit-abbr-n-m",
    /// Units: pounds per square inch.
    UNIT_ABBR_PSI => "unit-abbr-psi",
    /// Units: kilopascals.
    UNIT_ABBR_KPA => "unit-abbr-kpa",
    /// Units: bar.
    UNIT_ABBR_BAR => "unit-abbr-bar",
    /// Units: inches.
    UNIT_ABBR_IN => "unit-abbr-in",
    /// Units: millimeters.
    UNIT_ABBR_MM => "unit-abbr-mm",
    /// Unit: 32nds of an inch, after the number ("7/32 in").
    UNIT_ABBR_32NDS => "unit-abbr-32nds",
    /// Specs: a volume.
    SPEC_KIND_VOLUME => "spec-kind-volume",
    /// Specs: a torque.
    SPEC_KIND_TORQUE => "spec-kind-torque",
    /// Specs: a pressure.
    SPEC_KIND_PRESSURE => "spec-kind-pressure",
    /// Specs: a length or gap.
    SPEC_KIND_LENGTH => "spec-kind-length",
    /// Specs: the detail is too long.
    SPEC_BAD_DETAIL => "spec-bad-detail",
    /// Specs: the part number is too long.
    SPEC_BAD_PART_NUMBER => "spec-bad-part-number",
    /// Specs: the amount isn't above zero.
    SPEC_BAD_AMOUNT => "spec-bad-amount",
    /// Templates: the vehicle has no requirements to save.
    TEMPLATE_NOTHING_TO_SAVE => "template-nothing-to-save",
    /// A job's task: a spec to remember (torque, pressure, length).
    SPEC_REMINDER => "spec-reminder",
    /// A job: the specs its parts now differ from.
    SPEC_UPDATE_TITLE => "spec-update-title",
    /// A job: the job records what was used either way.
    SPEC_UPDATE_NOTE => "spec-update-note",
    /// A job: save it, and the ticked specs.
    SPEC_UPDATE_SAVE => "spec-update-save",
    /// A job: back to the form.
    SPEC_UPDATE_BACK => "spec-update-back",
    /// A spec's part number or amount that was empty.
    SPEC_UPDATE_NONE => "spec-update-none",
    /// The Maintenance tab: the specs view.
    MAINTENANCE_SPECS => "maintenance-specs",
    /// Specs: add one.
    SPEC_ADD => "spec-add",
    /// Specs: the new spec dialog's title.
    SPEC_ADD_TITLE => "spec-add-title",
    /// Specs: none yet.
    SPEC_NONE_YET => "spec-none-yet",
    /// Specs: the name field.
    SPEC_NAME => "spec-name",
    /// Specs: the kind of amount.
    SPEC_KIND => "spec-kind",
    /// Specs: no amount (a part number only).
    SPEC_KIND_NONE => "spec-kind-none",
    /// Specs: the amount field.
    SPEC_AMOUNT => "spec-amount",
    /// Specs: the unit field.
    SPEC_UNIT => "spec-unit",
    /// Specs: the detail field.
    SPEC_DETAIL => "spec-detail",
    /// Specs: the part number field.
    SPEC_PART_NUMBER => "spec-part-number",
    /// Specs: a part number, shown.
    SPEC_PART_NUMBER_SHOWN => "spec-part-number-shown",
    /// Specs: remove one.
    SPEC_REMOVE => "spec-remove",
    /// Usages: a road vehicle's default (#086).
    USAGE_DRIVABLE => "usage-drivable",
    /// Usages: a trailer's default.
    USAGE_TOWABLE => "usage-towable",
    /// Usages: equipment's default, and a kind without a profile.
    USAGE_USABLE => "usage-usable",
    /// Usages: the name is taken.
    USAGE_NAME_TAKEN => "usage-name-taken",
    /// Usages: the default can't be removed.
    USAGE_DEFAULT_STAYS => "usage-default-stays",
    /// Formulas: the word for distance, in an unusual unit.
    FORMULA_WORD_DISTANCE => "formula-word-distance",
    /// Formulas: the word for volume.
    FORMULA_WORD_VOLUME => "formula-word-volume",
    /// Formulas: the word for time.
    FORMULA_WORD_TIME => "formula-word-time",
    /// Formulas: the word for money.
    FORMULA_WORD_MONEY => "formula-word-money",
    /// Formulas: an unusual unit, from its parts (`$unit`).
    FORMULA_DIM_OTHER => "formula-dim-other",
    /// Formulas: a plain number.
    FORMULA_DIM_NUMBER => "formula-dim-number",
    /// Formulas: a distance.
    FORMULA_DIM_DISTANCE => "formula-dim-distance",
    /// Formulas: a volume.
    FORMULA_DIM_VOLUME => "formula-dim-volume",
    /// Formulas: a time.
    FORMULA_DIM_TIME => "formula-dim-time",
    /// Formulas: money.
    FORMULA_DIM_MONEY => "formula-dim-money",
    /// Formulas: fuel economy.
    FORMULA_DIM_ECONOMY => "formula-dim-economy",
    /// Formulas: money per distance.
    FORMULA_DIM_MONEY_PER_DISTANCE => "formula-dim-money-per-distance",
    /// Formulas: money per volume.
    FORMULA_DIM_MONEY_PER_VOLUME => "formula-dim-money-per-volume",
    /// Formulas: a speed.
    FORMULA_DIM_SPEED => "formula-dim-speed",
    /// Formulas refused: nothing typed.
    FORMULA_EMPTY => "formula-empty",
    /// Formulas refused: too long (`$max`).
    FORMULA_TOO_LONG => "formula-too-long",
    /// Formulas refused: it stops too soon.
    FORMULA_UNEXPECTED_END => "formula-unexpected-end",
    /// Formulas refused: something out of place (`$found`, `$position`).
    FORMULA_UNEXPECTED => "formula-unexpected",
    /// Formulas refused: a bracket never closed (`$position`).
    FORMULA_UNCLOSED => "formula-unclosed",
    /// Formulas refused: no such function (`$name`).
    FORMULA_UNKNOWN_FUNCTION => "formula-unknown-function",
    /// Formulas refused: round's places (`$max`).
    FORMULA_BAD_PLACES => "formula-bad-places",
    /// Formulas refused: no such value (`$key`).
    FORMULA_UNKNOWN_KEY => "formula-unknown-key",
    /// Formulas refused: a meter is needed (`$key`).
    FORMULA_NOT_A_METER => "formula-not-a-meter",
    /// Formulas refused: the Over's meter measures the wrong thing (`$key`, `$wanted`).
    FORMULA_WRONG_METER => "formula-wrong-meter",
    /// Formulas refused: hours without a meter.
    FORMULA_HOURS_NEED_METER => "formula-hours-need-meter",
    /// Formulas refused: adding different things (`$expression`, `$left`, `$right`).
    FORMULA_MISMATCH_PLUS => "formula-mismatch-plus",
    /// Formulas refused: subtracting different things (`$expression`, `$left`, `$right`).
    FORMULA_MISMATCH_MINUS => "formula-mismatch-minus",
    /// Formulas refused: a function's values measure different things (`$function`).
    FORMULA_MIXED_VALUES => "formula-mixed-values",
    /// Formulas refused: a past-events function inside another.
    FORMULA_NESTED_OVER => "formula-nested-over",
    /// Formulas refused: the result isn't what the field shows (`$found`, `$wanted`).
    FORMULA_WRONG_RESULT => "formula-wrong-result",
    /// Formulas, no value: a value left out (`$key`).
    FORMULA_NO_VALUE_MISSING => "formula-no-value-missing",
    /// Formulas, no value: nothing earlier to count from.
    FORMULA_NO_VALUE_NO_EARLIER => "formula-no-value-no-earlier",
    /// Formulas, no value: nothing in the Over.
    FORMULA_NO_VALUE_NOTHING_IN_OVER => "formula-no-value-nothing-in-over",
    /// Formulas, no value: a division by zero.
    FORMULA_NO_VALUE_DIVIDE_BY_ZERO => "formula-no-value-divide-by-zero",
    /// Formulas, no value: different currencies.
    FORMULA_NO_VALUE_MIXED_CURRENCIES => "formula-no-value-mixed-currencies",
    /// Formulas, no value: a mean needing values above zero.
    FORMULA_NO_VALUE_NOT_POSITIVE => "formula-no-value-not-positive",
    /// Formulas, no value: stddev of one value.
    FORMULA_NO_VALUE_TOO_FEW => "formula-no-value-too-few",
    /// Formulas, no value: no odometer for an Over.
    FORMULA_NO_VALUE_NO_ODOMETER => "formula-no-value-no-odometer",
    /// Formulas, no value: too big.
    FORMULA_NO_VALUE_NOT_FINITE => "formula-no-value-not-finite",
    /// Formulas, no value: the formula no longer fits.
    FORMULA_NO_VALUE_MISMATCH => "formula-no-value-mismatch",
    /// Formulas: a field or meter a formula uses (`$by`) can't go.
    FORMULA_IN_USE => "formula-in-use",
    /// Formulas: the ƒ badge's words.
    FORMULA_WORKED_OUT => "formula-worked-out",
    /// Formulas: a value per a unit (`$value`, `$unit`).
    FORMULA_PER => "formula-per",
    /// Calculated fields: shows as a number.
    SHOWS_NUMBER => "shows-number",
    /// Calculated fields: shows as a percentage.
    SHOWS_PERCENT => "shows-percent",
    /// Calculated fields: shows as a distance.
    SHOWS_DISTANCE => "shows-distance",
    /// Calculated fields: shows as a time.
    SHOWS_DURATION => "shows-duration",
    /// Calculated fields: shows as a volume.
    SHOWS_VOLUME => "shows-volume",
    /// Calculated fields: shows as fuel economy.
    SHOWS_ECONOMY => "shows-economy",
    /// Calculated fields: shows as money.
    SHOWS_MONEY => "shows-money",
    /// Calculated fields: shows as money per distance.
    SHOWS_MONEY_PER_DISTANCE => "shows-money-per-distance",
    /// Calculated fields: shows as money per volume.
    SHOWS_MONEY_PER_VOLUME => "shows-money-per-volume",
    /// Calculated fields: shows as a speed.
    SHOWS_SPEED => "shows-speed",
    /// Formulas: the check passes (`$what`).
    FORMULA_CHECK_OK => "formula-check-ok",
    /// Formulas: the heading over calculated values.
    FORMULA_ROWS => "formula-rows",
    /// Formulas: the formula box's label.
    FORMULA_LABEL => "formula-label",
    /// Formulas: opens the short help.
    FORMULA_HOW_TO => "formula-how-to",
    /// Formulas: the functions menu.
    FORMULA_FUNCTIONS => "formula-functions",
    /// Formulas: functions over values or past events.
    FORMULA_FUNCTIONS_OVER => "formula-functions-over",
    /// Formulas: functions over listed values.
    FORMULA_FUNCTIONS_LISTED => "formula-functions-listed",
    /// Formulas: functions on one value.
    FORMULA_FUNCTIONS_ONE => "formula-functions-one",
    /// Formulas: the values menu.
    FORMULA_VALUES => "formula-values",
    /// Formulas: about keys.
    FORMULA_VALUES_NOTE => "formula-values-note",
    /// Formulas: this event's values.
    FORMULA_VALUES_EVENT => "formula-values-event",
    /// Formulas: meters.
    FORMULA_VALUES_METERS => "formula-values-meters",
    /// Formulas: since the last event.
    FORMULA_VALUES_SINCE => "formula-values-since",
    /// Formulas: numbers with units.
    FORMULA_VALUES_NUMBERS => "formula-values-numbers",
    /// Formulas: the Over picker.
    FORMULA_OVER => "formula-over",
    /// Formulas: Over all events.
    FORMULA_OVER_CUMULATIVE => "formula-over-cumulative",
    /// Formulas: Over the last 5 events.
    FORMULA_OVER_EVENTS => "formula-over-events",
    /// Formulas: Over the last 3 months.
    FORMULA_OVER_MONTHS => "formula-over-months",
    /// Formulas: Over the last 1,000 mi.
    FORMULA_OVER_DISTANCE => "formula-over-distance",
    /// Formulas: what Over can be.
    FORMULA_OVER_NOTE => "formula-over-note",
    /// Formulas: the help's title.
    FORMULA_HELP_TITLE => "formula-help-title",
    /// Formulas help: values.
    FORMULA_HELP_VALUES => "formula-help-values",
    /// Formulas help: operators and units.
    FORMULA_HELP_OPERATORS => "formula-help-operators",
    /// Formulas help: Over.
    FORMULA_HELP_OVER => "formula-help-over",
    /// Formulas help: spaces around a minus.
    FORMULA_HELP_MINUS => "formula-help-minus",
    /// Formulas help: examples.
    FORMULA_HELP_EXAMPLES => "formula-help-examples",
    /// Formulas help: the full guide.
    FORMULA_HELP_GUIDE => "formula-help-guide",
    /// Formulas: the preview (`$kind`, `$value`).
    FORMULA_PREVIEW => "formula-preview",
    /// Calculated fields: what it shows as.
    FORMULA_SHOWS_AS => "formula-shows-as",
    /// Calculated fields: adding.
    FORMULA_FIELD_ADD_TITLE => "formula-field-add-title",
    /// Calculated fields: changing.
    FORMULA_FIELD_EDIT_TITLE => "formula-field-edit-title",
    /// Calculated fields: where it shows.
    FORMULA_SHOWN_ON_NOTE => "formula-shown-on-note",
    /// Derived meters: its value now (`$value`).
    FORMULA_NOW => "formula-now",
    /// Derived meters: adding.
    FORMULA_METER_ADD_TITLE => "formula-meter-add-title",
    /// Derived meters: changing.
    FORMULA_METER_EDIT_TITLE => "formula-meter-edit-title",
    /// Derived meters: what they are.
    FORMULA_METER_NOTE => "formula-meter-note",
    /// Formulas: the log form isn't complete enough yet.
    FORMULA_FILL_IN => "formula-fill-in",
    /// Derived meters: what it's worked out from (`$meters`).
    FORMULA_DERIVED_FROM => "formula-derived-from",
    /// Setup: add a calculated field.
    SETUP_ADD_CALCULATED => "setup-add-calculated",
    /// A tire's side, after its axle number: left.
    TIRE_LEFT => "tire-left",
    /// A tire's side, after its axle number: right.
    TIRE_RIGHT => "tire-right",
    /// A dual axle's outer tire.
    TIRE_OUTER => "tire-outer",
    /// A dual axle's inner tire.
    TIRE_INNER => "tire-inner",
    /// Error: a catalogue field already on the vehicle.
    CATALOGUE_ALREADY_THERE => "catalogue-already-there",
    /// Error: catalogue fields for kinds of events the vehicle lacks.
    CATALOGUE_NOT_FOR_THIS_KIND => "catalogue-not-for-this-kind",
    /// Error: the Tires set's axles.
    CATALOGUE_BAD_AXLES => "catalogue-bad-axles",
    /// Setup button: add fields from the catalogue.
    SETUP_ADD_FROM_CATALOGUE => "setup-add-from-catalogue",
    /// Dialog title: the catalogue; takes `name` (text).
    CATALOGUE_TITLE => "catalogue-title",
    /// Catalogue note.
    CATALOGUE_INTRO => "catalogue-intro",
    /// Catalogue heading: sets.
    CATALOGUE_SETS => "catalogue-sets",
    /// Catalogue heading: single fields.
    CATALOGUE_FIELDS => "catalogue-fields",
    /// A set's fields; takes `count` (number) and `fields` (text).
    CATALOGUE_SET_SUMMARY => "catalogue-set-summary",
    /// Catalogue set: tires.
    CATALOGUE_SET_TIRES => "catalogue-set-tires",
    /// The Tires set's summary.
    CATALOGUE_SET_TIRES_NOTE => "catalogue-set-tires-note",
    /// A catalogue field the vehicle has.
    CATALOGUE_ON_VEHICLE => "catalogue-on-vehicle",
    /// A catalogue field for events the vehicle lacks.
    CATALOGUE_NOT_FOR_VEHICLE => "catalogue-not-for-vehicle",
    /// Button: add from the catalogue.
    CATALOGUE_ADD => "catalogue-add",
    /// Dialog title: the Tires set.
    TIRES_TITLE => "tires-title",
    /// Form field: how many axles.
    TIRES_AXLES => "tires-axles",
    /// Form heading: tires on each axle.
    TIRES_ON_EACH => "tires-on-each",
    /// An axle, from 1 at the front; takes `number` (number).
    TIRES_AXLE => "tires-axle",
    /// Tires on an axle: two.
    TIRES_SINGLE => "tires-single",
    /// Tires on an axle: four (duals).
    TIRES_DUAL => "tires-dual",
    /// What the Tires set adds; takes `tires`, `fields` (numbers), `names` (text).
    TIRES_SUMMARY => "tires-summary",
    /// Tires form note.
    TIRES_UNITS_NOTE => "tires-units-note",
    /// Button: add the Tires set; takes `fields` (number).
    TIRES_ADD => "tires-add",
    /// Error: a vehicle type's name is taken.
    TYPE_NAME_TAKEN => "type-name-taken",
    /// Error: a type's catalogue fields.
    TYPE_BAD_CATALOGUE => "type-bad-catalogue",
    /// Error: a type's template is gone.
    TYPE_TEMPLATE_GONE => "type-template-gone",
    /// Error: a vehicle's type on another kind.
    TYPE_WRONG_KIND => "type-wrong-kind",
    /// Nav and title: Manage → Vehicle types (#090).
    NAV_VEHICLE_TYPES => "nav-vehicle-types",
    /// Vehicle types: what they are.
    TYPES_INTRO => "types-intro",
    /// Vehicle types: the kinds don't change.
    TYPES_KINDS_NOTE => "types-kinds-note",
    /// Button: add a vehicle type.
    TYPES_ADD => "types-add",
    /// Vehicle types: none.
    TYPES_NONE => "types-none",
    /// Vehicle types: nothing chosen.
    TYPES_SELECT_HINT => "types-select-hint",
    /// Link back to the list (phone).
    TYPES_BACK => "types-back",
    /// Heading: a type being added.
    TYPES_NEW => "types-new",
    /// Form field: the kind a type is built on.
    TYPES_BUILT_ON => "types-built-on",
    /// Note under Built on.
    TYPES_KEEPS => "types-keeps",
    /// Heading; takes `usage` (text).
    TYPES_DOCUMENTS => "types-documents",
    /// Note: no documents ticked.
    TYPES_NO_DOCUMENTS => "types-no-documents",
    /// Heading: what a type's vehicles start with.
    TYPES_STARTS_WITH => "types-starts-with",
    /// Its kind's meters; takes `list` (text).
    TYPES_METERS => "types-meters",
    /// Heading: the kind's fields.
    TYPES_KIND_FIELDS => "types-kind-fields",
    /// Heading: catalogue additions.
    TYPES_FROM_CATALOGUE => "types-from-catalogue",
    /// Note: no catalogue additions.
    TYPES_CATALOGUE_NONE => "types-catalogue-none",
    /// Select placeholder: add from the catalogue.
    TYPES_CATALOGUE_PICK => "types-catalogue-pick",
    /// A Tires choice; takes `axles` and `tires` (numbers).
    TYPES_TIRES => "types-tires",
    /// Form field: a type's template.
    TYPES_TEMPLATE => "types-template",
    /// Template choice: none.
    TYPES_TEMPLATE_NONE => "types-template-none",
    /// Note under Template.
    TYPES_TEMPLATE_NOTE => "types-template-note",
    /// Status: a type saved.
    TYPES_SAVED => "types-saved",
    /// Button: delete a type.
    TYPES_DELETE => "types-delete",
    /// Note under Delete type.
    TYPES_DELETE_NOTE => "types-delete-note",
    /// Dialog title; takes `name` (text).
    TYPES_DELETE_TITLE => "types-delete-title",
    /// Note: read only.
    TYPES_READ_ONLY => "types-read-only",
    /// Error: no such type.
    TYPES_NOT_FOUND => "types-not-found",
    /// Type icon.
    TYPE_ICON_CAR => "type-icon-car",
    /// Type icon.
    TYPE_ICON_TRUCK => "type-icon-truck",
    /// Type icon.
    TYPE_ICON_MOTORCYCLE => "type-icon-motorcycle",
    /// Type icon.
    TYPE_ICON_TRAILER => "type-icon-trailer",
    /// Type icon.
    TYPE_ICON_GENERATOR => "type-icon-generator",
    /// Type icon.
    TYPE_ICON_TRACTOR => "type-icon-tractor",
    /// Type icon.
    TYPE_ICON_BOAT => "type-icon-boat",
    /// Type icon.
    TYPE_ICON_AIRCRAFT => "type-icon-aircraft",
    /// Type icon.
    TYPE_ICON_BUS => "type-icon-bus",
    /// Type icon.
    TYPE_ICON_VAN => "type-icon-van",
    /// Type icon.
    TYPE_ICON_BICYCLE => "type-icon-bicycle",
    /// Type icon: a flag.
    TYPE_ICON_FLAG => "type-icon-flag",
    /// Type icon.
    TYPE_ICON_TOOL => "type-icon-tool",
    /// What a type starts with; takes `documents`, `template` (text), `meters`, `fields` (numbers).
    TYPE_SUMMARY => "type-summary",
    /// In the type summary: no documents.
    TYPE_NEEDS_NOTHING => "type-needs-nothing",
    /// In the type summary: no template.
    TYPE_NO_TEMPLATE => "type-no-template",
    /// In the type summary; takes `name` (text).
    TYPE_WITH_TEMPLATE => "type-with-template",
    /// Header: a vehicle's type and kind; takes `type` and `kind` (text).
    TYPE_OF_KIND => "type-of-kind",
    /// Add vehicle: heading over the types.
    ADD_VEHICLE_YOUR_TYPES => "add-vehicle-your-types",
    /// Add vehicle: rules left out; takes `list` (text).
    ADD_VEHICLE_LEFT_OUT => "add-vehicle-left-out",
    /// Form field: a vehicle's household type.
    SETUP_TYPE => "setup-type",
    /// Type choice: none.
    SETUP_TYPE_NONE => "setup-type-none",
    /// Note under Type.
    SETUP_TYPE_NOTE => "setup-type-note",
    /// Users: change a person's name and username.
    USERS_RENAME => "users-rename",
    /// Dialog title: change a name and username.
    RENAME_TITLE => "rename-title",
    /// Rename dialog note.
    RENAME_NOTE => "rename-note",
    /// Account menu: change your own name and username.
    ACCOUNT_RENAME => "account-rename",
    /// Household setting: who changes names.
    SETTING_OWN_NAMES => "setting-own-names",
    /// Choice: each person changes their own name.
    SETTING_OWN_NAMES_ON => "setting-own-names-on",
    /// Choice: only the Admin changes names.
    SETTING_OWN_NAMES_OFF => "setting-own-names-off",
    /// Household setting note.
    SETTING_OWN_NAMES_NOTE => "setting-own-names-note",
    /// Setup: add a derived meter.
    SETUP_ADD_DERIVED => "setup-add-derived",
    /// Formulas refused: not a derived meter's input (`$key`).
    FORMULA_NOT_AN_INPUT => "formula-not-an-input",
    /// Formulas refused: a calculated field used in a formula (`$key`).
    FORMULA_CALCULATED => "formula-calculated",
    /// Formulas refused: round, past events, or since the last in a derived meter.
    FORMULA_NOT_IN_DERIVED => "formula-not-in-derived",
    /// Meters refused: a derived meter can't be reset or required.
    METER_DERIVED_RESETTABLE => "meter-derived-resettable",
    /// Usages: Set up's section.
    USAGE_SECTION => "usage-section",
    /// Usages: what the section is for.
    USAGE_SECTION_NOTE => "usage-section-note",
    /// Usages: add one.
    USAGE_ADD => "usage-add",
    /// Usages: the dialog's title, adding.
    USAGE_ADD_TITLE => "usage-add-title",
    /// Usages: the dialog's title, changing.
    USAGE_EDIT_TITLE => "usage-edit-title",
    /// Usages: the name field.
    USAGE_NAME => "usage-name",
    /// Usages: the default's name, marked as the default.
    USAGE_DEFAULT_NAME => "usage-default-name",
    /// Usages: the document types needed, as a field.
    USAGE_DOCUMENTS => "usage-documents",
    /// Usages: what needing a document means.
    USAGE_DOCUMENTS_NOTE => "usage-documents-note",
    /// Usages: the documents one needs, listed.
    USAGE_NEEDS => "usage-needs",
    /// Usages: needs no documents.
    USAGE_NEEDS_NOTHING => "usage-needs-nothing",
    /// Usages: a requirement's "Needed for" field.
    USAGE_NEEDED_FOR => "usage-needed-for",
    /// Usages: what "Needed for" means.
    USAGE_NEEDED_FOR_NOTE => "usage-needed-for-note",
    /// Ready to use?: a usage that isn't ("Not drivable").
    READY_NOT => "ready-not",
    /// Ready to use?: the headline with things that block it.
    READY_BLOCKERS => "ready-blockers",
    /// Ready to use?: the headline with things due soon.
    READY_WARNINGS => "ready-warnings",
    /// Ready to use?: a document on file and current.
    READY_DOCUMENT_CURRENT => "ready-document-current",
    /// Ready to use?: a needed document not on file.
    READY_DOCUMENT_MISSING => "ready-document-missing",
    /// Ready to use?: an open High issue.
    READY_ISSUE_OPEN => "ready-issue-open",
    /// Ready to use?: a deferred High issue.
    READY_ISSUE_DEFERRED => "ready-issue-deferred",
    /// Ready to use?: nothing needed for the usage.
    READY_NOTHING => "ready-nothing",
    /// Ready to use?: it's advice, not a lock.
    READY_ADVISORY => "ready-advisory",
    /// A requirement: the specs its job uses.
    SPEC_CHECKLIST => "spec-checklist",
    /// A requirement: what ticking a spec does.
    SPEC_CHECKLIST_NOTE => "spec-checklist-note",
    /// A bundle: start a job with its tasks.
    SCHEDULE_LOG_SERVICE => "schedule-log-service",
    /// Navigation: the Templates screen.
    NAV_TEMPLATES => "nav-templates",
    /// Templates: what they are.
    TEMPLATES_INTRO => "templates-intro",
    /// Templates: none yet.
    TEMPLATES_NONE => "templates-none",
    /// Templates: what one holds.
    TEMPLATE_COUNTS => "template-counts",
    /// Templates: what applying one did.
    TEMPLATE_APPLIED => "template-applied",
    /// Templates: meter rules left out.
    TEMPLATE_LEFT_OUT => "template-left-out",
    /// Templates: apply one to a vehicle.
    TEMPLATE_APPLY_TO => "template-apply-to",
    /// Templates: apply it to the vehicle chosen.
    TEMPLATE_APPLY => "template-apply",
    /// Templates: rename one.
    TEMPLATE_RENAME => "template-rename",
    /// Templates: the name field.
    TEMPLATE_NAME => "template-name",
    /// Templates: removing one.
    TEMPLATE_REMOVE_TITLE => "template-remove-title",
    /// Templates: what removing one leaves.
    TEMPLATE_REMOVE_NOTE => "template-remove-note",
    /// Templates: it's gone.
    TEMPLATE_NOT_FOUND => "template-not-found",
    /// Set up: save the schedule as a template.
    TEMPLATE_SAVE_AS => "template-save-as",
    /// Set up: the save-as-template dialog's title.
    TEMPLATE_SAVE_TITLE => "template-save-title",
    /// Set up: start from a template.
    TEMPLATE_FROM => "template-from",
    /// Fuel: a stretch not counted, a fill-up missed.
    FUEL_DROPPED_MISSED => "fuel-dropped-missed",
    /// Fuel: a stretch not counted, a reading missing.
    FUEL_DROPPED_READING => "fuel-dropped-reading",
    /// Fuel: a stretch not counted, no distance.
    FUEL_DROPPED_DISTANCE => "fuel-dropped-distance",
    /// Fuel: a stretch's figure and distance.
    FUEL_STRETCH => "fuel-stretch",
    /// Fuel: the car's own figure.
    FUEL_CAR_SAID => "fuel-car-said",
    /// Fuel: a fill-up before the first full one.
    FUEL_PART_BEFORE => "fuel-part-before",
    /// Fuel: the full fill-up economy starts from.
    FUEL_PART_STARTS => "fuel-part-starts",
    /// Fuel: a partial fill-up waiting.
    FUEL_PART_WAITING => "fuel-part-waiting",
    /// Fuel: a partial fill-up added in.
    FUEL_PART_ADDED => "fuel-part-added",
    /// The Overview: the latest figure and the last-5 average.
    FUEL_OVERVIEW => "fuel-overview",
    /// Fuel: no figures yet.
    FUEL_NONE_YET => "fuel-none-yet",
    /// Fuel: the last 5 stretches' tile.
    FUEL_LAST_FIVE => "fuel-last-five",
    /// Fuel: the last 12 months' tile.
    FUEL_YEAR => "fuel-year",
    /// Fuel: the all-time tile.
    FUEL_ALL_TIME => "fuel-all-time",
    /// Fuel: how many stretches.
    FUEL_STRETCHES => "fuel-stretches",
    /// Fuel: the chart's heading.
    FUEL_CHART => "fuel-chart",
    /// Fuel: back to the chart.
    FUEL_SHOW_CHART => "fuel-show-chart",
    /// Fuel: the chart as a table.
    FUEL_SHOW_TABLE => "fuel-show-table",
    /// Fuel: how to see a stretch's details.
    FUEL_CHART_HINT => "fuel-chart-hint",
    /// Fuel: the average line's label.
    FUEL_AVERAGE_LINE => "fuel-average-line",
    /// Fuel table: when the stretch ended.
    FUEL_TABLE_ENDED => "fuel-table-ended",
    /// Fuel table: its fuel.
    FUEL_TABLE_FUEL => "fuel-table-fuel",
    /// Fuel table: its figure.
    FUEL_TABLE_FIGURE => "fuel-table-figure",
    /// Fuel breakdowns: highway.
    FUEL_HIGHWAY => "fuel-highway",
    /// Fuel breakdowns: towing.
    FUEL_TOWING => "fuel-towing",
    /// Fuel breakdowns: hauling.
    FUEL_HAULING => "fuel-hauling",
    /// Fuel breakdowns: towed vehicles.
    FUEL_TOWED => "fuel-towed",
    /// Fuel: 30% highway or less.
    FUEL_BAND_CITY => "fuel-band-city",
    /// Fuel: between.
    FUEL_BAND_MIXED => "fuel-band-mixed",
    /// Fuel: 70% highway or more.
    FUEL_BAND_HIGHWAY => "fuel-band-highway",
    /// Fuel: none.
    FUEL_BAND_NONE => "fuel-band-none",
    /// Fuel: under half.
    FUEL_BAND_SOME => "fuel-band-some",
    /// Fuel: half or more.
    FUEL_BAND_MOSTLY => "fuel-band-mostly",
    /// Fuel: no stretches in a band.
    FUEL_NOT_ENOUGH => "fuel-not-enough",
    /// Fuel: stretches towing nothing.
    FUEL_NOT_TOWING => "fuel-not-towing",
    /// Fuel: a towed vehicle the person can't see.
    FUEL_ANOTHER_VEHICLE => "fuel-another-vehicle",
    /// The fuel-up form: what Filled full means.
    FUEL_INFO_FULL => "fuel-info-full",
    /// The fuel-up form: what Missed previous fill-up means.
    FUEL_INFO_MISSED => "fuel-info-missed",
    /// An ⓘ button's name, wherever it explains something (#085, #096).
    INFO_LABEL => "info-label",
    /// Event: a reason is needed (skip, override, correction).
    EVENT_REASON_EMPTY => "event-reason-empty",
    /// Event: a reason over 500 characters.
    EVENT_REASON_TOO_LONG => "event-reason-too-long",
    /// Event: the performer's name is empty or too long.
    EVENT_BAD_PERFORMER => "event-bad-performer",
    /// Event: no place and no reason.
    EVENT_LOCATION_REQUIRED => "event-location-required",
    /// Event: a required reading or field is missing.
    EVENT_REQUIRED => "event-required",
    /// Event: a reading that doesn't fit its neighbours in time.
    EVENT_READING_OUT_OF_ORDER => "event-reading-out-of-order",
    /// Event: a field value of the wrong type or choice.
    EVENT_WRONG_VALUE => "event-wrong-value",
    /// Event: a fuel-up of zero.
    EVENT_NO_VOLUME => "event-no-volume",
    /// Event: a negative cost or zero fuel economy.
    EVENT_BAD_AMOUNT => "event-bad-amount",
    /// Event: a percentage over 100.
    EVENT_BAD_PERCENT => "event-bad-percent",
    /// Event: the vehicle is among its own towed vehicles.
    EVENT_TOWS_ITSELF => "event-tows-itself",
    /// Event: e.g. a fuel-up for a trailer.
    EVENT_WRONG_KIND => "event-wrong-kind",
    /// Event: a change to a finalized event.
    EVENT_FINALIZED => "event-finalized",
    /// Event: a correction of a draft.
    EVENT_NOT_FINALIZED => "event-not-finalized",
    /// Event: a correction of an event that was already corrected.
    EVENT_ALREADY_CORRECTED => "event-already-corrected",
    /// Event flag: no place could be given.
    EVENT_FLAG_MISSING_LOCATION => "event-flag-missing-location",
    /// Event flag: a required reading or field was skipped.
    EVENT_FLAG_SKIPPED => "event-flag-skipped",
    /// Event flag: a reading out of order was kept.
    EVENT_FLAG_READING_OVERRIDE => "event-flag-reading-override",
    /// Event flag: it corrects another event.
    EVENT_FLAG_CORRECTION => "event-flag-correction",
    /// Setup: the meter dialog's "Required for" heading.
    METER_REQUIRED_LABEL => "meter-required-label",
    /// Setup: what checking a kind means.
    METER_REQUIRED_NOTE => "meter-required-note",
    /// The + Log chooser's title.
    LOG_TITLE => "log-title",
    /// The + Log chooser: the vehicle dropdown.
    LOG_VEHICLE => "log-vehicle",
    /// The + Log chooser: last time's vehicle.
    LOG_LAST_TIME => "log-last-time",
    /// The + Log chooser: under Fuel-up.
    LOG_FUEL_DETAIL => "log-fuel-detail",
    /// The + Log chooser: under Reading.
    LOG_READING_DETAIL => "log-reading-detail",
    /// The + Log chooser: nothing to log for.
    LOG_NO_VEHICLES => "log-no-vehicles",
    /// Log form: the badge on a required item.
    LOG_REQUIRED => "log-required",
    /// Log form: a meter's latest reading.
    LOG_LAST_READING => "log-last-reading",
    /// Log form: skipping a required reading.
    LOG_SKIP => "log-skip",
    /// Log form: skipping a required field.
    LOG_SKIP_FIELD => "log-skip-field",
    /// Log form: a skipped item.
    LOG_SKIPPED => "log-skipped",
    /// Log form: the skip reason.
    LOG_SKIP_REASON => "log-skip-reason",
    /// Log form: stop skipping.
    LOG_UNSKIP => "log-unskip",
    /// Log form: the Admin's override box.
    LOG_OVERRIDE_TITLE => "log-override-title",
    /// Log form: the override reason.
    LOG_OVERRIDE_REASON => "log-override-reason",
    /// Log form: what the override does.
    LOG_OVERRIDE_NOTE => "log-override-note",
    /// Log form: a yes-or-no field's yes.
    LOG_YES => "log-yes",
    /// Log form: a yes-or-no field's no.
    LOG_NO => "log-no",
    /// Log form: the fuel section.
    LOG_SECTION_FUEL => "log-section-fuel",
    /// Log form: the fuel volume.
    LOG_VOLUME => "log-volume",
    /// Log form: the fuel's total price.
    LOG_PRICE => "log-price",
    /// Log form: the price per gallon or liter.
    LOG_PER_UNIT => "log-per-unit",
    /// Log form: full fill.
    LOG_FILLED_FULL => "log-filled-full",
    /// Log form: an earlier fill-up wasn't logged.
    LOG_MISSED => "log-missed",
    /// Log form: the when and where section.
    LOG_SECTION_WHEN_WHERE => "log-section-when-where",
    /// Log form: logged as now.
    LOG_NOW => "log-now",
    /// Log form: change the date or place.
    LOG_CHANGE => "log-change",
    /// Log form: the date.
    LOG_DATE => "log-date",
    /// Log form: the time.
    LOG_TIME => "log-time",
    /// Log form: the event's time zone.
    LOG_ZONE => "log-zone",
    /// Log form: choose one of your saved places.
    LOG_SAVED_PLACE => "log-saved-place",
    /// Log form: done choosing the place.
    LOG_PLACE_DONE => "log-place-done",
    /// Log form: no place at all.
    LOG_NO_PLACE => "log-no-place",
    /// Log form: the no-place reason.
    LOG_NO_PLACE_REASON => "log-no-place-reason",
    /// Log form: stop saying there's no place.
    LOG_PLACE_AFTER_ALL => "log-place-after-all",
    /// Log form: the driving section.
    LOG_FOLD_DRIVING => "log-fold-driving",
    /// Log form: the driving summary.
    LOG_PCT_HIGHWAY => "log-pct-highway",
    /// Log form: the driving summary.
    LOG_PCT_TOWING => "log-pct-towing",
    /// Log form: the driving summary.
    LOG_PCT_HAULING => "log-pct-hauling",
    /// Log form: the highway slider.
    LOG_HIGHWAY => "log-highway",
    /// Log form: the towing slider.
    LOG_TOWING => "log-towing",
    /// Log form: the hauling slider.
    LOG_HAULING => "log-hauling",
    /// Log form: the vehicles towed.
    LOG_TOWED => "log-towed",
    /// Log form: the other meters and fields.
    LOG_FOLD_MORE => "log-fold-more",
    /// Log form: nothing in a folded section.
    LOG_FOLD_MORE_EMPTY => "log-fold-more-empty",
    /// Log form: the fuel economy the vehicle shows.
    LOG_REPORTED_ECONOMY => "log-reported-economy",
    /// Log form: the who and notes section.
    LOG_FOLD_WHO => "log-fold-who",
    /// Log form: done by the person logging it (summary).
    LOG_WHO_ME => "log-who-me",
    /// Log form: the who summary without notes.
    LOG_NOTES_NONE => "log-notes-none",
    /// Log form: the who summary with notes.
    LOG_NOTES_SOME => "log-notes-some",
    /// Log form: who did it.
    LOG_DONE_BY => "log-done-by",
    /// Log form: done by the person logging it.
    LOG_DONE_BY_ME => "log-done-by-me",
    /// Log form: done by someone else.
    LOG_DONE_BY_SOMEONE => "log-done-by-someone",
    /// Log form: someone else's name.
    LOG_THEIR_NAME => "log-their-name",
    /// Log form: someone else's contact.
    LOG_THEIR_CONTACT => "log-their-contact",
    /// Log form: notes.
    LOG_NOTES => "log-notes",
    /// Log form: by Save.
    LOG_DRAFT_NOTE => "log-draft-note",
    /// Log form: save.
    LOG_SAVE => "log-save",
    /// Log form: while saving.
    LOG_SAVING => "log-saving",
    /// Log form: saved, with warnings.
    LOG_SAVED => "log-saved",
    /// Log form: a field above its range.
    LOG_WARNING_ABOVE => "log-warning-above",
    /// Log form: a field below its range.
    LOG_WARNING_BELOW => "log-warning-below",
    /// Log form: the Admin kept a reading.
    LOG_WARNING_KEPT => "log-warning-kept",
    /// Log form: leave after saving.
    LOG_DONE => "log-done",
    /// Screen title: one event.
    SCREEN_EVENT => "screen-event",
    /// Screen title: editing a draft.
    SCREEN_EDIT_EVENT => "screen-edit-event",
    /// Screen title: correcting an event.
    SCREEN_CORRECT_EVENT => "screen-correct-event",
    /// An event that isn't there.
    EVENT_NOT_FOUND => "event-not-found",
    /// Log form: a reading below the one before.
    LOG_CLASH_BELOW => "log-clash-below",
    /// Log form: a reading above the one after.
    LOG_CLASH_ABOVE => "log-clash-above",
    /// Log form: the tick marking a reading as a reset.
    LOG_RESET => "log-reset",
    /// Log form: under a reset reading; takes `name`, `from`, `to`, and `unit`.
    LOG_RESET_DONE => "log-reset-done",
    /// Log form: the button on a refused reading of a resettable meter.
    LOG_IT_WAS_A_RESET => "log-it-was-a-reset",
    /// A reading higher than an earlier one on a meter counting down; takes `value`, `unit`,
    /// and `date`.
    LOG_CLASH_ABOVE_EARLIER => "log-clash-above-earlier",
    /// A reading lower than a later one on a meter counting down; takes `value`, `unit`, and
    /// `date`.
    LOG_CLASH_BELOW_LATER => "log-clash-below-later",
    /// Correct form: what correcting does.
    LOG_CORRECT_NOTE => "log-correct-note",
    /// Correct form: the reason.
    LOG_CORRECT_REASON => "log-correct-reason",
    /// Event page: a draft's status.
    EVENT_STATUS_DRAFT => "event-status-draft",
    /// Event page: a finalized event's status.
    EVENT_STATUS_FINALIZED => "event-status-finalized",
    /// Event page: hours until a draft locks.
    EVENT_LOCKS_HOURS => "event-locks-hours",
    /// Event page: minutes until a draft locks.
    EVENT_LOCKS_MINUTES => "event-locks-minutes",
    /// Event page: a draft due to lock now.
    EVENT_LOCKS_SOON => "event-locks-soon",
    /// Event page: finalize a draft.
    EVENT_FINALIZE_NOW => "event-finalize-now",
    /// Event page: delete a draft.
    EVENT_DELETE => "event-delete",
    /// Event page: correct a finalized event.
    EVENT_CORRECT => "event-correct",
    /// Event page: on an original that was corrected.
    EVENT_CORRECTED_BY => "event-corrected-by",
    /// Event page: link to the correction.
    EVENT_SEE_CORRECTION => "event-see-correction",
    /// Event page: on a correction.
    EVENT_CORRECTS => "event-corrects",
    /// Event page: link to the original.
    EVENT_SEE_ORIGINAL => "event-see-original",
    /// Event page: a full fill.
    EVENT_FILLED_FULL => "event-filled-full",
    /// Event page: not a full fill.
    EVENT_PARTIAL_FILL => "event-partial-fill",
    /// Event page: the place's name.
    EVENT_PLACE_NAME => "event-place-name",
    /// Event page: the city, state, and country.
    EVENT_PLACE => "event-place",
    /// Event page: why there's no place.
    EVENT_NO_PLACE => "event-no-place",
    /// Event page: where the location came from.
    EVENT_FROM => "event-from",
    /// Event page: from the device.
    EVENT_SOURCE_GPS => "event-source-gps",
    /// Event page: from a saved place.
    EVENT_SOURCE_SAVED => "event-source-saved",
    /// Event page: picked on a map.
    EVENT_SOURCE_MAP => "event-source-map",
    /// Event page: typed in.
    EVENT_SOURCE_MANUAL => "event-source-manual",
    /// Event page: the event's zone.
    EVENT_ZONE => "event-zone",
    /// Event page: a skipped item.
    EVENT_SKIPPED_BECAUSE => "event-skipped-because",
    /// Event page: the economy the vehicle showed.
    EVENT_REPORTED_ECONOMY => "event-reported-economy",
    /// Event page: done by the person who logged it.
    EVENT_DONE_BY_LOGGER => "event-done-by-logger",
    /// Event page: the Admin's override reason.
    EVENT_OVERRIDE => "event-override",
    /// Event page: the event was typed.
    EVENT_TYPED => "event-typed",
    /// Event page: the event was spoken.
    EVENT_VOICE => "event-voice",
    /// Event page: the event was imported.
    EVENT_IMPORTED => "event-imported",
    /// Event page: the record section.
    EVENT_RECORD => "event-record",
    /// Event page: who logged it and when.
    EVENT_LOGGED => "event-logged",
    /// Event page: when it last changed.
    EVENT_LAST_EDITED => "event-last-edited",
    /// Event page: who finalized it and when.
    EVENT_FINALIZED_ROW => "event-finalized-row",
    /// Event page: finalized automatically.
    EVENT_BY_SERVER => "event-by-server",
    /// Finalize now's confirmation.
    EVENT_FINALIZE_TITLE => "event-finalize-title",
    /// Finalize now's confirmation.
    EVENT_FINALIZE_TEXT => "event-finalize-text",
    /// Finalize now's confirmation: the button.
    EVENT_FINALIZE => "event-finalize",
    /// Delete's confirmation.
    EVENT_DELETE_TITLE => "event-delete-title",
    /// Delete's confirmation.
    EVENT_DELETE_TEXT => "event-delete-text",
    /// Setup: a field shown on no kind of event.
    FIELD_NO_KINDS => "field-no-kinds",
    /// Setup: the field dialog's "Shown on" checkboxes.
    FIELD_SHOWN_ON => "field-shown-on",
    /// Setup: what "Shown on" means for a field.
    FIELD_KIND_NOTE => "field-kind-note",
    /// Setup: what "Required for" means for a field.
    FIELD_REQUIRED_FOR_NOTE => "field-required-for-note",
    /// A month's full name, for headings.
    MONTH_LONG_1 => "month-long-1",
    /// A month's full name, for headings.
    MONTH_LONG_2 => "month-long-2",
    /// A month's full name, for headings.
    MONTH_LONG_3 => "month-long-3",
    /// A month's full name, for headings.
    MONTH_LONG_4 => "month-long-4",
    /// A month's full name, for headings.
    MONTH_LONG_5 => "month-long-5",
    /// A month's full name, for headings.
    MONTH_LONG_6 => "month-long-6",
    /// A month's full name, for headings.
    MONTH_LONG_7 => "month-long-7",
    /// A month's full name, for headings.
    MONTH_LONG_8 => "month-long-8",
    /// A month's full name, for headings.
    MONTH_LONG_9 => "month-long-9",
    /// A month's full name, for headings.
    MONTH_LONG_10 => "month-long-10",
    /// A month's full name, for headings.
    MONTH_LONG_11 => "month-long-11",
    /// A month's full name, for headings.
    MONTH_LONG_12 => "month-long-12",
    /// Timeline: show every event.
    TIMELINE_ALL => "timeline-all",
    /// Timeline: only fuel-ups.
    TIMELINE_FUEL_UPS => "timeline-fuel-ups",
    /// Timeline: only readings.
    TIMELINE_READINGS => "timeline-readings",
    /// Timeline: no events.
    TIMELINE_EMPTY => "timeline-empty",
    /// Timeline: an original that was corrected.
    TIMELINE_CORRECTED => "timeline-corrected",
    /// Timeline: a draft.
    TIMELINE_DRAFT => "timeline-draft",
    /// Overview: no fuel-ups.
    PANEL_FUEL_NONE => "panel-fuel-none",
    /// Overview: open the Timeline.
    PANEL_SEE_TIMELINE => "panel-see-timeline",
    /// Overview: the newest event.
    PANEL_LAST_ACTIVITY => "panel-last-activity",
    /// Overview: no events.
    PANEL_NO_ACTIVITY => "panel-no-activity",
    /// Overview: the newest event is finalized.
    PANEL_FINALIZED => "panel-finalized",
    /// Overview: when a meter's latest reading was.
    PANEL_READING_WHEN => "panel-reading-when",
    /// Overview: a meter with no readings.
    PANEL_NO_READINGS => "panel-no-readings",
    /// The tag on a server that isn't the household's main one, e.g. "test server".
    INSTANCE_TAG => "instance-tag",
    /// The instance tag's tooltip.
    INSTANCE_TAG_NOTE => "instance-tag-note",
    /// Squawk severity: minor.
    SEVERITY_LOW => "severity-low",
    /// Squawk severity: get it looked at.
    SEVERITY_MEDIUM => "severity-medium",
    /// Squawk severity: keeps it out of use.
    SEVERITY_HIGH => "severity-high",
    /// What High means for a car, truck, or motorcycle.
    SQUAWK_HIGH_NOT_DRIVABLE => "squawk-high-not-drivable",
    /// What High means for a trailer.
    SQUAWK_HIGH_NOT_TOWABLE => "squawk-high-not-towable",
    /// What High means for equipment, and kinds without a profile.
    SQUAWK_HIGH_OUT_OF_SERVICE => "squawk-high-out-of-service",
    /// Squawk status: not dealt with yet.
    SQUAWK_STATUS_OPEN => "squawk-status-open",
    /// Squawk status: put off at the latest maintenance.
    SQUAWK_STATUS_DEFERRED => "squawk-status-deferred",
    /// Squawk status: signed off.
    SQUAWK_STATUS_RESOLVED => "squawk-status-resolved",
    /// Squawk: no description.
    SQUAWK_DESCRIPTION_EMPTY => "squawk-description-empty",
    /// Squawk: a description over 500 characters.
    SQUAWK_DESCRIPTION_TOO_LONG => "squawk-description-too-long",
    /// Finish: an outstanding squawk left as it was.
    SQUAWK_UNDISPOSITIONED => "squawk-undispositioned",
    /// A squawk dispositioned twice in one event.
    SQUAWK_DISPOSITIONED_TWICE => "squawk-dispositioned-twice",
    /// A disposition of a squawk that isn't outstanding.
    SQUAWK_NOT_OUTSTANDING => "squawk-not-outstanding",
    /// Requirement: a meter rule of zero or less.
    REQUIREMENT_BAD_INTERVAL => "requirement-bad-interval",
    /// Requirement: a calendar rule out of its unit's range.
    REQUIREMENT_BAD_CALENDAR => "requirement-bad-calendar",
    /// Requirement: two rules of one kind.
    REQUIREMENT_REPEATED_RULE => "requirement-repeated-rule",
    /// Bundle: no requirements.
    BUNDLE_EMPTY => "bundle-empty",
    /// Bundle: a repeated or unknown requirement.
    BUNDLE_BAD_ITEM => "bundle-bad-item",
    /// Maintenance: a part that doesn't fit.
    EVENT_BAD_PART => "event-bad-part",
    /// Maintenance: a misplaced or invalid next due date.
    EVENT_BAD_NEXT_DUE => "event-bad-next-due",
    /// Maintenance: resetting from end readings that don't exist.
    EVENT_NO_END_READINGS => "event-no-end-readings",
    /// Maintenance: an end reading below the start.
    EVENT_END_BELOW_START => "event-end-below-start",
    /// A reading marked as a reset on a meter that can't be reset.
    EVENT_NOT_RESETTABLE => "event-not-resettable",
    /// Maintenance: Finish on a fuel-up or reading, or Finalize now on a job.
    EVENT_FINISH_JOBS_ONLY => "event-finish-jobs-only",
    /// Squawk: changing or removing one that a job has already dealt with.
    SQUAWK_DISPOSITIONED => "squawk-dispositioned",
    /// Requirement: removing one a task has done.
    REQUIREMENT_IN_USE => "requirement-in-use",
    /// Copy schedule: the vehicle already has requirements.
    SCHEDULE_NOT_EMPTY => "schedule-not-empty",
    /// Message title: a forgotten maintenance or repair draft.
    INBOX_FORGOTTEN_JOB => "inbox-forgotten-job",
    /// Message text: a forgotten maintenance or repair draft.
    INBOX_FORGOTTEN_JOB_BODY => "inbox-forgotten-job-body",
    /// Message button: open the forgotten job.
    INBOX_OPEN_JOB => "inbox-open-job",
    /// What squawks are called (#064): "issue", with its plural, capitalized forms, and article
    /// as attributes.
    SQUAWK_WORD_ISSUE => "squawk-word-issue",
    /// What squawks are called: "squawk".
    SQUAWK_WORD_SQUAWK => "squawk-word-squawk",
    /// What squawks are called: "fault".
    SQUAWK_WORD_FAULT => "squawk-word-fault",
    /// What squawks are called: "write-up".
    SQUAWK_WORD_WRITE_UP => "squawk-word-write-up",
    /// Settings: what squawks are called.
    SETTING_SQUAWK_WORD => "setting-squawk-word",
    /// Settings: one choice of what squawks are called, e.g. "Issues".
    SQUAWK_WORD_CHOICE => "squawk-word-choice",
    /// Vehicle tab: its squawks.
    TAB_SQUAWKS => "tab-squawks",
    /// Vehicle tab: its squawks, with how many are outstanding; takes `count`.
    TAB_SQUAWKS_COUNT => "tab-squawks-count",
    /// Top bar title: one squawk's page.
    SCREEN_SQUAWK => "screen-squawk",
    /// Button: open a new squawk.
    SQUAWK_NEW => "squawk-new",
    /// Event page button: open a squawk found on this event.
    SQUAWK_REPORT => "squawk-report",
    /// Sheet title for a new squawk; takes `vehicle`.
    SQUAWK_SHEET_TITLE => "squawk-sheet-title",
    /// Sheet title when changing a squawk.
    SQUAWK_SHEET_EDIT_TITLE => "squawk-sheet-edit-title",
    /// Sheet: the description's label.
    SQUAWK_DESCRIPTION_LABEL => "squawk-description-label",
    /// Sheet: the severity's label.
    SQUAWK_SEVERITY_LABEL => "squawk-severity-label",
    /// Sheet: what High means; takes `word` (e.g. Not drivable).
    SQUAWK_HIGH_NOTE => "squawk-high-note",
    /// Sheet: unfold the notes and when it was noticed.
    SQUAWK_MORE => "squawk-more",
    /// Sheet: the notes' label.
    SQUAWK_NOTES_LABEL => "squawk-notes-label",
    /// Sheet: the date it was noticed.
    SQUAWK_NOTICED_DATE => "squawk-noticed-date",
    /// A squawk that's gone, or can't be seen.
    SQUAWK_NOT_FOUND => "squawk-not-found",
    /// Overview card: nothing outstanding.
    SQUAWKS_NONE_OUTSTANDING => "squawks-none-outstanding",
    /// Overview card: to the Squawks tab.
    SQUAWKS_ALL => "squawks-all",
    /// Squawks tab filter; takes `count`.
    SQUAWKS_FILTER_OUTSTANDING => "squawks-filter-outstanding",
    /// Squawks tab filter; takes `count`.
    SQUAWKS_FILTER_RESOLVED => "squawks-filter-resolved",
    /// Squawks tab filter: everything.
    SQUAWKS_FILTER_ALL => "squawks-filter-all",
    /// Squawks tab: nothing under this filter.
    SQUAWKS_NONE_HERE => "squawks-none-here",
    /// Squawks tab: nothing chosen yet.
    SQUAWKS_SELECT_HINT => "squawks-select-hint",
    /// A squawk's page: who opened it; takes `name` and `date`.
    SQUAWK_OPENED_BY => "squawk-opened-by",
    /// A squawk's page: the event it was found on; takes `event`.
    SQUAWK_FOUND_ON => "squawk-found-on",
    /// The found-on event, until it's loaded.
    SQUAWK_FOUND_ON_EVENT => "squawk-found-on-event",
    /// A squawk's page: its notes.
    SQUAWK_NOTES_HEADING => "squawk-notes-heading",
    /// A squawk's page: its history.
    SQUAWK_HISTORY_HEADING => "squawk-history-heading",
    /// History: opened; takes `severity`.
    SQUAWK_HISTORY_OPENED => "squawk-history-opened",
    /// History: a job signed it off.
    SQUAWK_HISTORY_SIGNED_OFF => "squawk-history-signed-off",
    /// History: a job deferred it; takes `reason`.
    SQUAWK_HISTORY_DEFERRED => "squawk-history-deferred",
    /// History: the job, linked; takes `date`.
    SQUAWK_HISTORY_JOB => "squawk-history-job",
    /// A squawk a job has dealt with.
    SQUAWK_LOCKED_NOTE => "squawk-locked-note",
    /// Button: remove a squawk opened by mistake.
    SQUAWK_REMOVE => "squawk-remove",
    /// Remove dialog: its title.
    SQUAWK_REMOVE_TITLE => "squawk-remove-title",
    /// Remove dialog: what it does.
    SQUAWK_REMOVE_TEXT => "squawk-remove-text",
    /// + Log: the squawk tile's line.
    LOG_SQUAWK_DETAIL => "log-squawk-detail",
    /// Setup: where the maintenance schedule is.
    SETUP_SCHEDULE_MOVED => "setup-schedule-moved",
    /// Maintenance tab view: what's tracked.
    MAINTENANCE_SCHEDULE => "maintenance-schedule",
    /// Maintenance tab view: the maintenance and repairs.
    MAINTENANCE_JOBS => "maintenance-jobs",
    /// Maintenance tab view: setting the schedule up.
    MAINTENANCE_SET_UP => "maintenance-set-up",
    /// Jobs: the drafts' heading.
    TIMELINE_IN_PROGRESS => "timeline-in-progress",
    /// A job's row: how many tasks; takes `count`.
    TIMELINE_TASK_COUNT => "timeline-task-count",
    /// Jobs: none yet.
    JOBS_EMPTY => "jobs-empty",
    /// Rules: periodic ones; takes `rules` (e.g. 5,000 mi or 6 months).
    SCHEDULE_EVERY => "schedule-every",
    /// Rules: between two rules.
    SCHEDULE_OR => "schedule-or",
    /// Rules: a calendar rule; takes `count`.
    SCHEDULE_MONTHS => "schedule-months",
    /// Rules: a calendar rule in days; takes `count`.
    SCHEDULE_DAYS => "schedule-days",
    /// Rules: a calendar rule in years; takes `count`.
    SCHEDULE_YEARS => "schedule-years",
    /// Rules: a fixed date with no date yet.
    SCHEDULE_FIXED => "schedule-fixed",
    /// Rules: a fixed date; takes `date`.
    SCHEDULE_FIXED_NEXT => "schedule-fixed-next",
    /// Rules: none.
    SCHEDULE_WHEN_NEEDED => "schedule-when-needed",
    /// Schedule card: when it was last done.
    SCHEDULE_LAST_DONE => "schedule-last-done",
    /// Schedule card: never done.
    SCHEDULE_NOT_DONE => "schedule-not-done",
    /// Schedule card: the job that last did it.
    SCHEDULE_THE_JOB => "schedule-the-job",
    /// Schedule and Set up: the bundles.
    SCHEDULE_BUNDLES => "schedule-bundles",
    /// Set up: the requirements.
    SCHEDULE_REQUIREMENTS => "schedule-requirements",
    /// Schedule: nothing set up.
    SCHEDULE_EMPTY_TITLE => "schedule-empty-title",
    /// Schedule: what to set up.
    SCHEDULE_EMPTY_HINT => "schedule-empty-hint",
    /// Schedule: nothing set up, for those who can't.
    SCHEDULE_NOTHING_TRACKED => "schedule-nothing-tracked",
    /// Schedule: to Set up.
    SCHEDULE_SET_IT_UP => "schedule-set-it-up",
    /// Button: copy a schedule from another vehicle.
    SCHEDULE_COPY_FROM => "schedule-copy-from",
    /// Button: add a requirement.
    SCHEDULE_ADD_REQUIREMENT => "schedule-add-requirement",
    /// Button: add a bundle.
    SCHEDULE_ADD_BUNDLE => "schedule-add-bundle",
    /// Set up: no requirements.
    SCHEDULE_NONE_YET => "schedule-none-yet",
    /// Set up: no bundles.
    SCHEDULE_NO_BUNDLES => "schedule-no-bundles",
    /// Set up: a requirement turned off.
    SCHEDULE_OFF => "schedule-off",
    /// Set up: about removing.
    SCHEDULE_REMOVE_NOTE => "schedule-remove-note",
    /// Requirement dialog: adding one.
    SCHEDULE_ADD_REQUIREMENT_TITLE => "schedule-add-requirement-title",
    /// Requirement and bundle dialogs: the name.
    SCHEDULE_NAME => "schedule-name",
    /// Requirement dialog: whether it's on.
    SCHEDULE_IN_USE => "schedule-in-use",
    /// Requirement dialog: the rules' heading.
    SCHEDULE_DUE_WHEN => "schedule-due-when",
    /// Requirement dialog: add a meter rule.
    SCHEDULE_ADD_METER_RULE => "schedule-add-meter-rule",
    /// Requirement dialog: add a calendar rule.
    SCHEDULE_ADD_CALENDAR_RULE => "schedule-add-calendar-rule",
    /// Requirement dialog: add a fixed date.
    SCHEDULE_ADD_FIXED_RULE => "schedule-add-fixed-rule",
    /// Requirement dialog: add a "when a meter reaches" rule.
    SCHEDULE_ADD_REACHES_RULE => "schedule-add-reaches-rule",
    /// Requirement dialog: before the meter of a "reaches" rule.
    SCHEDULE_WHEN_LABEL => "schedule-when-label",
    /// Requirement dialog: between the meter and the mark of a "reaches" rule.
    SCHEDULE_REACHES_LABEL => "schedule-reaches-label",
    /// A "reaches" rule in words; takes `meter` and `value` ("15 %").
    SCHEDULE_REACHES => "schedule-reaches",
    /// Requirement dialog: about the rules.
    SCHEDULE_RULES_HINT => "schedule-rules-hint",
    /// A rule's inputs: every.
    SCHEDULE_EVERY_LABEL => "schedule-every-label",
    /// A rule's kind: the calendar.
    SCHEDULE_CALENDAR => "schedule-calendar",
    /// A calendar rule's unit: months.
    SCHEDULE_MONTHS_LABEL => "schedule-months-label",
    /// A calendar rule's unit: days.
    SCHEDULE_UNIT_DAYS => "schedule-unit-days",
    /// A calendar rule's unit: years.
    SCHEDULE_UNIT_YEARS => "schedule-unit-years",
    /// A calendar rule's unit menu, for screen readers.
    SCHEDULE_CALENDAR_UNIT => "schedule-calendar-unit",
    /// A calendar rule: due by the month's end.
    SCHEDULE_END_OF_MONTH => "schedule-end-of-month",
    /// A rule's kind: a fixed date.
    SCHEDULE_FIXED_LABEL => "schedule-fixed-label",
    /// A fixed date's first date.
    SCHEDULE_FIRST_DUE => "schedule-first-due",
    /// Bundle dialog: adding one.
    SCHEDULE_ADD_BUNDLE_TITLE => "schedule-add-bundle-title",
    /// Bundle dialog: changing one.
    SCHEDULE_EDIT_BUNDLE_TITLE => "schedule-edit-bundle-title",
    /// Bundle dialog: its requirements.
    SCHEDULE_BUNDLE_COVERS => "schedule-bundle-covers",
    /// Schedule: a bundle card's requirements; takes `names`.
    SCHEDULE_BUNDLE_COVERS_LIST => "schedule-bundle-covers-list",
    /// Schedule: a bundle card's label.
    SCHEDULE_BUNDLE_LABEL => "schedule-bundle-label",
    /// Schedule: how many requirements a bundle covers; takes `count`.
    SCHEDULE_BUNDLE_COUNT => "schedule-bundle-count",
    /// Remove dialog; takes `name`.
    SCHEDULE_REMOVE_TITLE => "schedule-remove-title",
    /// Copy dialog; takes `vehicle`.
    SCHEDULE_COPY_TITLE => "schedule-copy-title",
    /// Copy dialog: the vehicle to copy from.
    SCHEDULE_COPY_FROM_LABEL => "schedule-copy-from-label",
    /// Copy dialog: no other vehicles.
    SCHEDULE_COPY_NO_VEHICLES => "schedule-copy-no-vehicles",
    /// Copy dialog: what comes; takes `requirements` and `bundles`.
    SCHEDULE_COPY_SUMMARY => "schedule-copy-summary",
    /// Copy dialog: meter rules left out; takes `vehicle`.
    SCHEDULE_COPY_LEFT_OUT => "schedule-copy-left-out",
    /// Copy dialog's button.
    SCHEDULE_COPY => "schedule-copy",
    /// + Log: the maintenance tile's line.
    LOG_MAINTENANCE_DETAIL => "log-maintenance-detail",
    /// + Log: the repair tile's line.
    LOG_REPAIR_DETAIL => "log-repair-detail",
    /// A job's draft status (it never locks by itself).
    EVENT_STATUS_JOB_DRAFT => "event-status-job-draft",
    /// A squawk's page: start a repair of it.
    SQUAWK_REPAIR_THIS => "squawk-repair-this",
    /// Work log: the readings at the end.
    WORK_END_READINGS => "work-end-readings",
    /// Work log: ask for readings at the end.
    WORK_ADD_END_READINGS => "work-add-end-readings",
    /// Work log: one end reading's label; takes `meter` and `unit`.
    WORK_END_READING => "work-end-reading",
    /// Work log: the tasks.
    WORK_TASKS => "work-tasks",
    /// Work log: add a task from a requirement.
    WORK_FROM_REQUIREMENT => "work-from-requirement",
    /// Work log: add a bundle's tasks.
    WORK_FROM_BUNDLE => "work-from-bundle",
    /// Work log: add a typed task.
    WORK_ADD_TASK => "work-add-task",
    /// Work log: no tasks yet.
    WORK_NO_TASKS => "work-no-tasks",
    /// A task with no title yet.
    WORK_UNTITLED_TASK => "work-untitled-task",
    /// The open task's fold button, for screen readers.
    WORK_FOLD_TASK => "work-fold-task",
    /// A folded task: how many parts; takes `count`.
    WORK_PART_COUNT => "work-part-count",
    /// A task's title, as a placeholder.
    WORK_TASK_TITLE => "work-task-title",
    /// A task's requirement; takes `name`.
    WORK_TASK_FOR => "work-task-for",
    /// A task's parts.
    WORK_PARTS => "work-parts",
    /// A part: what it is.
    WORK_PART_WHAT => "work-part-what",
    /// A part: its number.
    WORK_PART_NUMBER => "work-part-number",
    /// A part: how many.
    WORK_PART_QUANTITY => "work-part-quantity",
    /// A part: the price of one.
    WORK_PART_PRICE => "work-part-price",
    /// Add a part.
    WORK_ADD_PART => "work-add-part",
    /// A task's labor time.
    WORK_LABOR_TIME => "work-labor-time",
    /// A task's labor cost; takes `currency`.
    WORK_LABOR_COST => "work-labor-cost",
    /// Which readings reset the requirement.
    WORK_RESETS_FROM => "work-resets-from",
    /// Resets from the start readings.
    WORK_RESETS_START => "work-resets-start",
    /// Resets from the end readings.
    WORK_RESETS_END => "work-resets-end",
    /// A fixed-date rule's next due date.
    WORK_NEXT_DUE => "work-next-due",
    /// A task's total; takes `total`.
    WORK_TASK_TOTAL => "work-task-total",
    /// Work log: the squawks to deal with; takes `count`.
    WORK_SQUAWKS => "work-squawks",
    /// Work log: no open squawks.
    WORK_NO_SQUAWKS => "work-no-squawks",
    /// Work log: open a squawk found during the job.
    WORK_OPEN_SQUAWK => "work-open-squawk",
    /// A squawk: fixed.
    WORK_SIGN_OFF => "work-sign-off",
    /// A squawk: put off.
    WORK_DEFER => "work-defer",
    /// A sign-off: the task that fixed it.
    WORK_FIXED_BY => "work-fixed-by",
    /// A sign-off with no task.
    WORK_FIXED_BY_NONE => "work-fixed-by-none",
    /// A deferral's reason.
    WORK_DEFER_WHY => "work-defer-why",
    /// A disposition keeping the severity.
    WORK_SEVERITY_SAME => "work-severity-same",
    /// Work log: a repair's own section.
    WORK_REPAIR => "work-repair",
    /// A repair's complaint.
    WORK_COMPLAINT => "work-complaint",
    /// A repair's cause.
    WORK_CAUSE => "work-cause",
    /// About a repair's tasks.
    WORK_REPAIR_NOTE => "work-repair-note",
    /// Work log: the total.
    WORK_TOTAL => "work-total",
    /// Work log: save without finishing.
    WORK_SAVE_DRAFT => "work-save-draft",
    /// Finish a job.
    WORK_FINISH => "work-finish",
    /// Finish dialog: its title.
    WORK_FINISH_TITLE => "work-finish-title",
    /// Finish check: readings given.
    WORK_CHECK_READINGS_OK => "work-check-readings-ok",
    /// Finish check: readings missing.
    WORK_CHECK_READINGS_MISSING => "work-check-readings-missing",
    /// Finish check: a place.
    WORK_CHECK_PLACE_OK => "work-check-place-ok",
    /// Finish check: no place.
    WORK_CHECK_PLACE_MISSING => "work-check-place-missing",
    /// Finish check: a squawk not dealt with; takes `description`.
    WORK_CHECK_UNDECIDED => "work-check-undecided",
    /// Finish dialog: what it does.
    WORK_FINISH_LOCKS => "work-finish-locks",
    /// Finish dialog: back to the form.
    WORK_FINISH_BACK => "work-finish-back",
    /// Finish dialog: finish.
    WORK_FINISH_LOCK => "work-finish-lock",
    /// A finished job's status; takes `date`.
    EVENT_STATUS_JOB_FINISHED => "event-status-job-finished",
    /// A job's tile: the total.
    JOB_TOTAL => "job-total",
    /// A job's total, split; takes `parts` and `labor`.
    JOB_SPLIT => "job-split",
    /// A job's labor.
    JOB_LABOR => "job-labor",
    /// A part's or labor's cost, as a column.
    JOB_COST => "job-cost",
    /// A job with no tasks.
    JOB_NO_TASKS => "job-no-tasks",
    /// A task reset its requirement from the start readings.
    JOB_RESETS_START => "job-resets-start",
    /// A task reset its requirement from the end readings.
    JOB_RESETS_END => "job-resets-end",
    /// A task's next due date; takes `date`.
    JOB_NEXT_DUE => "job-next-due",
    /// A task's notes; takes `notes`.
    JOB_NOTES => "job-notes",
    /// A job's page: the squawks it dealt with.
    JOB_SQUAWKS => "job-squawks",
    /// A sign-off's task; takes `task`.
    JOB_FIXED_BY => "job-fixed-by",
    /// A deferral, on a job's page.
    JOB_DEFERRED => "job-deferred",
    /// A squawk found during the job; takes `description` and `severity`.
    JOB_FOUND => "job-found",
    /// A job's row: squawks signed off; takes `count`.
    TIMELINE_SIGNED_OFF => "timeline-signed-off",
    /// A job's row: squawks deferred; takes `count`.
    TIMELINE_DEFERRED => "timeline-deferred",
    /// Settings: the word is the household's, set by its Admin.
    SETTING_SQUAWK_WORD_HOUSEHOLD => "setting-squawk-word-household",
    /// Photo size: Small.
    PHOTO_SIZE_SMALL => "photo-size-small",
    /// Photo size: Medium.
    PHOTO_SIZE_MEDIUM => "photo-size-medium",
    /// Photo size: Large.
    PHOTO_SIZE_LARGE => "photo-size-large",
    /// Attachment: an empty file.
    ATTACHMENT_EMPTY => "attachment-empty",
    /// Attachment: a photo that isn't a JPEG or PNG.
    ATTACHMENT_NOT_A_PHOTO => "attachment-not-a-photo",
    /// Attachment: a HEIC photo that wasn't converted.
    ATTACHMENT_HEIC_PHOTO => "attachment-heic-photo",
    /// Attachment: a document that isn't a PDF.
    ATTACHMENT_NOT_A_PDF => "attachment-not-a-pdf",
    /// Attachment: a photo over 25 MB.
    ATTACHMENT_PHOTO_TOO_LARGE => "attachment-photo-too-large",
    /// Attachment: a PDF over 50 MB.
    ATTACHMENT_PDF_TOO_LARGE => "attachment-pdf-too-large",
    /// Attachment: a file with no name.
    ATTACHMENT_NAME_EMPTY => "attachment-name-empty",
    /// Attachment: a file name over 255 characters.
    ATTACHMENT_NAME_TOO_LONG => "attachment-name-too-long",
    /// Attachment: a photo with no width or height.
    ATTACHMENT_NO_SIZE => "attachment-no-size",
    /// Attachment: a camera name over 100 characters.
    ATTACHMENT_CAMERA_TOO_LONG => "attachment-camera-too-long",
    /// Attachment: a PDF with no pages.
    ATTACHMENT_NO_PAGES => "attachment-no-pages",
    /// Attachment: on a task the job doesn't have.
    ATTACHMENT_NO_SUCH_TASK => "attachment-no-such-task",
    /// Attachment: a file reference that isn't a SHA-256.
    ATTACHMENT_BAD_HASH => "attachment-bad-hash",
    /// Attachment: changing anything but where it is.
    ATTACHMENT_UNCHANGEABLE => "attachment-unchangeable",
    /// Document status: in force.
    DOCUMENT_STATUS_CURRENT => "document-status-current",
    /// Document status: past its expiry.
    DOCUMENT_STATUS_EXPIRED => "document-status-expired",
    /// Document status: renewed.
    DOCUMENT_STATUS_SUPERSEDED => "document-status-superseded",
    /// Document: a type that isn't known.
    DOCUMENT_UNKNOWN_TYPE => "document-unknown-type",
    /// Document: a number over 60 characters.
    DOCUMENT_NUMBER_TOO_LONG => "document-number-too-long",
    /// Document: an issuer over 100 characters.
    DOCUMENT_ISSUER_TOO_LONG => "document-issuer-too-long",
    /// Document: expires before it's issued or takes effect.
    DOCUMENT_EXPIRES_BEFORE_ISSUED => "document-expires-before-issued",
    /// Document: renews one the vehicle doesn't have.
    DOCUMENT_RENEWS_UNKNOWN => "document-renews-unknown",
    /// Document: renews another type.
    DOCUMENT_RENEWS_OTHER_TYPE => "document-renews-other-type",
    /// Document: renews one that's already renewed.
    DOCUMENT_ALREADY_RENEWED => "document-already-renewed",
    /// Document: a plate on something other than a registration.
    DOCUMENT_PLATE_NOT_REGISTRATION => "document-plate-not-registration",
    /// Document: a plate that isn't this vehicle's.
    DOCUMENT_UNKNOWN_PLATE => "document-unknown-plate",
    /// Plate: no number.
    PLATE_NUMBER_EMPTY => "plate-number-empty",
    /// Plate: a number over 15 characters.
    PLATE_NUMBER_TOO_LONG => "plate-number-too-long",
    /// Plate: no issuing authority.
    PLATE_NEEDS_AUTHORITY => "plate-needs-authority",
    /// Plate: a state or province that isn't in the list.
    PLATE_UNKNOWN_REGION => "plate-unknown-region",
    /// Plate: a country code that isn't two letters.
    PLATE_BAD_COUNTRY => "plate-bad-country",
    /// Plate: an other authority with no name.
    PLATE_AUTHORITY_EMPTY => "plate-authority-empty",
    /// Plate: an authority's name over 60 characters.
    PLATE_AUTHORITY_TOO_LONG => "plate-authority-too-long",
    /// Plate: retired before it was issued.
    PLATE_RETIRED_BEFORE_ISSUED => "plate-retired-before-issued",
    /// Attachment: a photo or PDF the server couldn't read.
    ATTACHMENT_UNREADABLE => "attachment-unreadable",
    /// Attachment: a file that wasn't uploaded first.
    ATTACHMENT_NOT_UPLOADED => "attachment-not-uploaded",
    /// Attachment: an original while the household has them off.
    ATTACHMENT_ORIGINALS_OFF => "attachment-originals-off",
    /// Attachment: on a finished event.
    ATTACHMENT_EVENT_FINISHED => "attachment-event-finished",
    /// Document: removing one a later one renews.
    DOCUMENT_RENEWED => "document-renewed",
    /// Plate: removing one a registration names.
    PLATE_IN_USE => "plate-in-use",
    /// Messages: the nightly file check failed.
    INBOX_FILE_CHECK_FAILED => "inbox-file-check-failed",
    /// Messages: the file check's text.
    INBOX_FILE_CHECK_BODY => "inbox-file-check-body",
    /// Attachments: a squawk's, a vehicle's, or a fuel-up's heading.
    ATTACHMENT_PHOTOS => "attachment-photos",
    /// Attachments: a task's heading.
    ATTACHMENT_TASK_PHOTOS => "attachment-task-photos",
    /// Attachments: a job's own heading.
    ATTACHMENT_JOB_PHOTOS => "attachment-job-photos",
    /// Attachments: the tile that adds one.
    ATTACHMENT_ADD => "attachment-add",
    /// Attachments: a PDF tile's page count; takes `count`.
    ATTACHMENT_PDF_PAGES => "attachment-pdf-pages",
    /// Attachments: the add sheet's title (photos and PDFs).
    ATTACHMENT_ADD_PHOTO => "attachment-add-photo",
    /// Attachments: take one with the camera.
    ATTACHMENT_TAKE_PHOTO => "attachment-take-photo",
    /// Attachments: under Take photo.
    ATTACHMENT_TAKE_PHOTO_HINT => "attachment-take-photo-hint",
    /// Attachments: choose existing ones.
    ATTACHMENT_CHOOSE_PHOTOS => "attachment-choose-photos",
    /// Attachments: under Choose photos.
    ATTACHMENT_CHOOSE_PHOTOS_HINT => "attachment-choose-photos-hint",
    /// Attachments: the size picker's heading, and a photo's size.
    ATTACHMENT_SIZE => "attachment-size",
    /// Photo size: about how big Small is.
    PHOTO_SIZE_SMALL_HINT => "photo-size-small-hint",
    /// Photo size: about how big Medium is.
    PHOTO_SIZE_MEDIUM_HINT => "photo-size-medium-hint",
    /// Photo size: about how big Large is.
    PHOTO_SIZE_LARGE_HINT => "photo-size-large-hint",
    /// Attachments: keep the file as taken (#036).
    ATTACHMENT_KEEP_ORIGINAL => "attachment-keep-original",
    /// Attachments: adding several; takes `at` and `count`.
    ATTACHMENT_ADDING => "attachment-adding",
    /// Attachments: one that wasn't added; takes `name` and `problem`.
    ATTACHMENT_FAILED => "attachment-failed",
    /// Attachments: closes the sheet after a problem.
    ATTACHMENT_DONE => "attachment-done",
    /// Attachments: leaves the viewer.
    ATTACHMENT_BACK => "attachment-back",
    /// Attachments: which one in the viewer; takes `at` and `count`.
    ATTACHMENT_POSITION => "attachment-position",
    /// Attachments: the previous one.
    ATTACHMENT_PREVIOUS => "attachment-previous",
    /// Attachments: the next one.
    ATTACHMENT_NEXT => "attachment-next",
    /// Attachments: when a photo was taken.
    ATTACHMENT_TAKEN => "attachment-taken",
    /// Attachments: where a photo was taken.
    ATTACHMENT_WHERE => "attachment-where",
    /// Attachments: the camera.
    ATTACHMENT_CAMERA => "attachment-camera",
    /// Attachments: who added it and when.
    ATTACHMENT_ADDED => "attachment-added",
    /// Attachments: takes `name` and `date`.
    ATTACHMENT_ADDED_BY => "attachment-added-by",
    /// Attachments: save the file.
    ATTACHMENT_DOWNLOAD => "attachment-download",
    /// Attachments: save the original as taken.
    ATTACHMENT_ORIGINAL => "attachment-original",
    /// Attachments: where a download went (desktop); takes `path`.
    ATTACHMENT_SAVED_TO => "attachment-saved-to",
    /// Attachments: the remove dialog's title.
    ATTACHMENT_REMOVE_TITLE => "attachment-remove-title",
    /// Attachments: the remove dialog's text.
    ATTACHMENT_REMOVE_TEXT => "attachment-remove-text",
    /// Attachments: on a new job, before it's saved.
    ATTACHMENT_SAVE_FIRST => "attachment-save-first",
    /// Attachments: tasks were removed since the last save.
    ATTACHMENT_SAVE_TO_SEE => "attachment-save-to-see",
    /// Attachments: choose a PDF.
    ATTACHMENT_CHOOSE_PDF => "attachment-choose-pdf",
    /// Attachments: under Choose a PDF.
    ATTACHMENT_CHOOSE_PDF_HINT => "attachment-choose-pdf-hint",
    /// Attachments: a PDF the viewer couldn't open.
    ATTACHMENT_PDF_CANT_SHOW => "attachment-pdf-cant-show",
    /// PDF viewer: smaller.
    PDF_ZOOM_OUT => "pdf-zoom-out",
    /// PDF viewer: bigger.
    PDF_ZOOM_IN => "pdf-zoom-in",
    /// PDF viewer: the page as wide as the viewer.
    PDF_FIT_WIDTH => "pdf-fit-width",
    /// PDF viewer: the page in view; takes `page` and `pages`.
    PDF_PAGE_OF => "pdf-page-of",
    /// Settings: keeping originals (#036).
    SETTING_ORIGINALS => "setting-originals",
    /// Settings: Maintainers and Admins may keep them.
    SETTING_ORIGINALS_ALLOWED => "setting-originals-allowed",
    /// Settings: nobody keeps them.
    SETTING_ORIGINALS_OFF => "setting-originals-off",
    /// Settings: what keeping originals means.
    SETTING_ORIGINALS_NOTE => "setting-originals-note",
    /// Log form: the When and where fold's summary with no place yet.
    LOG_PLACE_NEEDED => "log-place-needed",
    /// Log form: the When and where fold's summary with no place, and why.
    LOG_NO_PLACE_SUMMARY => "log-no-place-summary",
    /// Work log: an end reading the same as the start one.
    WORK_COPY_FROM_START => "work-copy-from-start",
    /// Log form: the currency its amounts are in.
    LOG_CURRENCY => "log-currency",
    /// Documents tab: the documents' heading.
    DOCUMENTS_HEADING => "documents-heading",
    /// Documents tab: add one.
    DOCUMENTS_ADD => "documents-add",
    /// Documents tab: none yet.
    DOCUMENTS_NONE => "documents-none",
    /// Documents tab: the plate's heading.
    DOCUMENTS_PLATE => "documents-plate",
    /// Documents tab: add a plate.
    DOCUMENTS_ADD_PLATE => "documents-add-plate",
    /// Documents tab: no plate yet.
    DOCUMENTS_NO_PLATE => "documents-no-plate",
    /// Documents tab: earlier plates, folded; takes `count`.
    DOCUMENTS_EARLIER_PLATES => "documents-earlier-plates",
    /// Documents tab: what a document renewed, folded; takes `count`.
    DOCUMENTS_EARLIER => "documents-earlier",
    /// Documents tab: a document's scans.
    DOCUMENTS_SCANS => "documents-scans",
    /// Documents tab: renew one.
    DOCUMENTS_RENEW => "documents-renew",
    /// Documents: when issued; takes `date`.
    DOCUMENT_ISSUED_ON => "document-issued-on",
    /// Documents: when it takes effect; takes `date`.
    DOCUMENT_EFFECTIVE_ON => "document-effective-on",
    /// Documents and plates: when it expires; takes `date`.
    DOCUMENT_EXPIRES_ON => "document-expires-on",
    /// Documents: no expiry.
    DOCUMENT_NEVER_EXPIRES => "document-never-expires",
    /// Documents: a current one close to its expiry; takes `days`.
    DOCUMENT_EXPIRES_IN => "document-expires-in",
    /// Documents: the add dialog's title.
    DOCUMENTS_ADD_TITLE => "documents-add-title",
    /// Documents: the renew dialog's title.
    DOCUMENTS_RENEW_TITLE => "documents-renew-title",
    /// Documents: the edit dialog's title.
    DOCUMENTS_EDIT_TITLE => "documents-edit-title",
    /// Documents: what renewing does.
    DOCUMENTS_RENEW_NOTE => "documents-renew-note",
    /// Documents: save a renewal.
    DOCUMENTS_RENEW_SAVE => "documents-renew-save",
    /// Documents: its type.
    DOCUMENTS_TYPE => "documents-type",
    /// Documents: a type of the household's own.
    DOCUMENTS_TYPE_OTHER => "documents-type-other",
    /// Documents: the household's own type's name.
    DOCUMENTS_TYPE_NAME => "documents-type-name",
    /// Documents: an own type with no name.
    DOCUMENTS_NAME_NEEDED => "documents-name-needed",
    /// Documents: its number.
    DOCUMENTS_NUMBER => "documents-number",
    /// Documents: who issued it.
    DOCUMENTS_ISSUER => "documents-issuer",
    /// Documents and plates: the issue date.
    DOCUMENTS_ISSUED => "documents-issued",
    /// Documents: when it takes effect.
    DOCUMENTS_EFFECTIVE => "documents-effective",
    /// Documents and plates: the expiry date.
    DOCUMENTS_EXPIRES => "documents-expires",
    /// Documents: a registration's plate.
    DOCUMENTS_PLATE_FIELD => "documents-plate-field",
    /// Documents: a registration with no plate.
    DOCUMENTS_NO_PLATE_CHOICE => "documents-no-plate-choice",
    /// Documents: what a registration's expiry does.
    DOCUMENTS_PLATE_FOLLOWS => "documents-plate-follows",
    /// Documents and plates: notes.
    DOCUMENTS_NOTES => "documents-notes",
    /// Documents and plates: notes too long.
    DOCUMENTS_NOTES_TOO_LONG => "documents-notes-too-long",
    /// Documents: where scans are added.
    DOCUMENTS_SCANS_LATER => "documents-scans-later",
    /// Documents: remove, for good.
    DOCUMENTS_REMOVE_CONFIRM => "documents-remove-confirm",
    /// Plates: the add dialog's title.
    PLATE_ADD_TITLE => "plate-add-title",
    /// Plates: the edit dialog's title.
    PLATE_EDIT_TITLE => "plate-edit-title",
    /// Plates: what adding one does.
    PLATE_ADD_NOTE => "plate-add-note",
    /// Plates: save a new one.
    PLATE_ADD_SAVE => "plate-add-save",
    /// Plates: who issued it.
    PLATE_ISSUED_BY => "plate-issued-by",
    /// Plates: a US state.
    PLATE_BY_STATE => "plate-by-state",
    /// Plates: a Canadian province or territory.
    PLATE_BY_PROVINCE => "plate-by-province",
    /// Plates: a country.
    PLATE_BY_COUNTRY => "plate-by-country",
    /// Plates: another authority.
    PLATE_BY_OTHER => "plate-by-other",
    /// Plates: the state.
    PLATE_STATE => "plate-state",
    /// Plates: the province or territory.
    PLATE_PROVINCE => "plate-province",
    /// Plates: the country.
    PLATE_COUNTRY => "plate-country",
    /// Plates: another authority's name.
    PLATE_OTHER => "plate-other",
    /// Plates: its number.
    PLATE_NUMBER => "plate-number",
    /// Plates: when it stopped being used.
    PLATE_RETIRED => "plate-retired",
    /// Plates: since when; takes `date`.
    PLATE_SINCE => "plate-since",
    /// Plates: retired; takes `date`.
    PLATE_RETIRED_ON => "plate-retired-on",
    /// Plates: the expiry comes from the registration.
    PLATE_FROM_REGISTRATION => "plate-from-registration",
    /// Plates: one moved over with no authority yet.
    PLATE_CHOOSE_AUTHORITY => "plate-choose-authority",
    /// Plates: remove, for good.
    PLATE_REMOVE_CONFIRM => "plate-remove-confirm",
    /// Attachments: a picked photo.
    ATTACHMENT_KIND_PHOTO => "attachment-kind-photo",
    /// Attachments: a picked PDF.
    ATTACHMENT_KIND_PDF => "attachment-kind-pdf",
    /// Attachments: take a picked file off the list; takes `name`.
    ATTACHMENT_UNPICK => "attachment-unpick",
    /// Attachments: add what's picked; takes `count`.
    ATTACHMENT_ADD_COUNT => "attachment-add-count",
    /// Event kind: acquired.
    EVENT_KIND_ACQUIRED => "event-kind-acquired",
    /// Event kind: sent out for service.
    EVENT_KIND_SENT_OUT => "event-kind-sent-out",
    /// Event kind: back from service.
    EVENT_KIND_RETURNED => "event-kind-returned",
    /// Event kind: disposed of.
    EVENT_KIND_DISPOSED => "event-kind-disposed",
    /// Disposal: sold.
    DISPOSAL_SOLD => "disposal-sold",
    /// Disposal: traded in.
    DISPOSAL_TRADED_IN => "disposal-traded-in",
    /// Disposal: scrapped.
    DISPOSAL_SCRAPPED => "disposal-scrapped",
    /// Disposal: given away.
    DISPOSAL_GIVEN_AWAY => "disposal-given-away",
    /// Disposal: returned to the vendor.
    DISPOSAL_RETURNED_TO_VENDOR => "disposal-returned-to-vendor",
    /// Disposal: lost or stolen.
    DISPOSAL_LOST_OR_STOLEN => "disposal-lost-or-stolen",
    /// Disposal: something else.
    DISPOSAL_OTHER => "disposal-other",
    /// Event: a work order, carrier, or tracking number too long.
    EVENT_TEXT_TOO_LONG => "event-text-too-long",
    /// Event: a second acquisition.
    EVENT_ALREADY_ACQUIRED => "event-already-acquired",
    /// Event: a send-out while already out.
    EVENT_ALREADY_OUT => "event-already-out",
    /// Event: a return when not out.
    EVENT_NOT_OUT => "event-not-out",
    /// Event: a return dated before its send-out.
    EVENT_RETURN_BEFORE_SEND_OUT => "event-return-before-send-out",
    /// Event: a second disposal.
    EVENT_ALREADY_DISPOSED => "event-already-disposed",
    /// Event: something new for a disposed vehicle.
    EVENT_VEHICLE_DISPOSED => "event-vehicle-disposed",
    /// Messages: a vehicle not back from service.
    INBOX_OVERDUE_RETURN => "inbox-overdue-return",
    /// Messages: the overdue return's text; takes `vehicle` and `date`.
    INBOX_OVERDUE_RETURN_BODY => "inbox-overdue-return-body",
    /// Inbox: a desktop unlocked after wrong tries (phaseplan-3.md 3d).
    INBOX_FAILED_UNLOCKS => "inbox-failed-unlocks",
    /// Inbox: its text.
    INBOX_FAILED_UNLOCKS_BODY => "inbox-failed-unlocks-body",
    /// Messages: a desktop's clock is far ahead (title).
    INBOX_CLOCK_AHEAD => "inbox-clock-ahead",
    /// Messages: a desktop's clock is far ahead (text).
    INBOX_CLOCK_AHEAD_BODY => "inbox-clock-ahead-body",
    /// Messages: open the send-out.
    INBOX_OPEN_SEND_OUT => "inbox-open-send-out",
    /// Messages: something on a vehicle is coming up (#083).
    INBOX_DUE_COMING_UP => "inbox-due-coming-up",
    /// Messages: something on a vehicle is due soon.
    INBOX_DUE_SOON => "inbox-due-soon",
    /// Messages: something on a vehicle is due very soon.
    INBOX_DUE_VERY_SOON => "inbox-due-very-soon",
    /// Messages: something on a vehicle is overdue.
    INBOX_DUE_OVERDUE => "inbox-due-overdue",
    /// Messages: what comes due, on which vehicle, and what's left (text).
    INBOX_DUE_BODY => "inbox-due-body",
    /// Messages: open the vehicle's Maintenance tab.
    INBOX_OPEN_MAINTENANCE => "inbox-open-maintenance",
    /// Messages: open the vehicle's Documents tab.
    INBOX_OPEN_DOCUMENTS => "inbox-open-documents",
    /// Messages: no backup exported from this computer for 30 days (title).
    INBOX_BACKUP_REMINDER => "inbox-backup-reminder",
    /// Messages: no backup exported from this computer for 30 days (text).
    INBOX_BACKUP_REMINDER_BODY => "inbox-backup-reminder-body",
    /// Messages: open Export backup….
    INBOX_EXPORT_BACKUP => "inbox-export-backup",
    /// Messages: a snooze that can't be used.
    MESSAGES_BAD_SNOOZE => "messages-bad-snooze",
    /// Messages: a due message's row and title, "Outback: Engine oil & filter".
    INBOX_DUE_ROW => "inbox-due-row",
    /// Messages: the snooze button and its menu.
    SNOOZE => "snooze",
    /// Snooze: for a day.
    SNOOZE_DAY => "snooze-day",
    /// Snooze: for a week.
    SNOOZE_WEEK => "snooze-week",
    /// Snooze: for a month.
    SNOOZE_MONTH => "snooze-month",
    /// Snooze: a time or an amount, whichever comes first.
    SNOOZE_EITHER => "snooze-either",
    /// Snooze: choose days and an amount.
    SNOOZE_CUSTOM => "snooze-custom",
    /// Snooze: the days field.
    SNOOZE_DAYS => "snooze-days",
    /// Snooze: the amount field, named by its meter.
    SNOOZE_OR_METER => "snooze-or-meter",
    /// Snooze: how the two fields work together.
    SNOOZE_HINT => "snooze-hint",
    /// Messages: when a snoozed message wakes.
    MESSAGES_SNOOZED_UNTIL => "messages-snoozed-until",
    /// Messages: bring a snoozed message back now.
    MESSAGES_WAKE => "messages-wake",
    /// Messages: the filter for snoozed messages, with how many.
    MESSAGES_FILTER_SNOOZED => "messages-filter-snoozed",
    /// Due & squawks: the filter for everything.
    DUE_FILTER_ALL => "due-filter-all",
    /// Due & squawks: the filter for overdue items.
    DUE_FILTER_OVERDUE => "due-filter-overdue",
    /// Due & squawks: the filter for items due soon or very soon.
    DUE_FILTER_SOON => "due-filter-soon",
    /// Due & squawks: the filter for open squawks (the household's word).
    DUE_FILTER_SQUAWKS => "due-filter-squawks",
    /// Due & squawks: the squawks' heading.
    DUE_LIST_SQUAWKS => "due-list-squawks",
    /// Due & squawks: nothing to show.
    DUE_LIST_NOTHING => "due-list-nothing",
    /// The fleet strip's name, for screen readers.
    FLEET_LABEL => "fleet-label",
    /// The fleet strip: overdue items.
    FLEET_OVERDUE => "fleet-overdue",
    /// The fleet strip: items due soon or very soon.
    FLEET_DUE_SOON => "fleet-due-soon",
    /// The fleet strip: open squawks (the household's word).
    FLEET_SQUAWKS => "fleet-squawks",
    /// The fleet strip: nothing waiting to be sent.
    FLEET_SYNCED => "fleet-synced",
    /// The fleet strip: changes waiting to be sent.
    FLEET_WAITING => "fleet-waiting",
    /// The fleet strip: the desktop is offline.
    FLEET_OFFLINE => "fleet-offline",
    /// Settings: when what's due starts sending messages.
    SETTING_DUE_MESSAGES => "setting-due-messages",
    /// Settings: what the starting step means.
    SETTING_DUE_MESSAGES_NOTE => "setting-due-messages-note",
    /// Log: what an acquisition records.
    LOG_ACQUIRED_DETAIL => "log-acquired-detail",
    /// Log: what a send-out records.
    LOG_SENT_OUT_DETAIL => "log-sent-out-detail",
    /// Log: what a return records.
    LOG_RETURNED_DETAIL => "log-returned-detail",
    /// Log: what a disposal records.
    LOG_DISPOSED_DETAIL => "log-disposed-detail",
    /// Reference documents: no title or too long.
    REFERENCE_BAD_TITLE => "reference-bad-title",
    /// Reference documents: the authority too long.
    REFERENCE_AUTHORITY_TOO_LONG => "reference-authority-too-long",
    /// Reference documents: a bad or repeated number.
    REFERENCE_BAD_NUMBER => "reference-bad-number",
    /// Reference documents: the revision too long.
    REFERENCE_REVISION_TOO_LONG => "reference-revision-too-long",
    /// Reference documents: not a web address.
    REFERENCE_BAD_URL => "reference-bad-url",
    /// Reference documents: effective before issued.
    REFERENCE_EFFECTIVE_BEFORE_ISSUED => "reference-effective-before-issued",
    /// Requirements: done again and again.
    COMPLIANCE_RECURRING => "compliance-recurring",
    /// Requirements: done once.
    COMPLIANCE_ONE_TIME => "compliance-one-time",
    /// Requirements: not done yet.
    REQUIREMENT_STATUS_OPEN => "requirement-status-open",
    /// Requirements: a one-time one, done.
    REQUIREMENT_STATUS_COMPLIED => "requirement-status-complied",
    /// Requirements: a recurring one in use.
    REQUIREMENT_STATUS_ACTIVE => "requirement-status-active",
    /// Requirements: doesn't apply.
    REQUIREMENT_STATUS_NOT_APPLICABLE => "requirement-status-not-applicable",
    /// Requirements: a one-time one with intervals.
    REQUIREMENT_ONE_TIME_WITH_RULES => "requirement-one-time-with-rules",
    /// Reference type: a recall.
    REFERENCE_RECALL => "reference-recall",
    /// Reference type: a technical service bulletin.
    REFERENCE_TECHNICAL_SERVICE_BULLETIN => "reference-technical-service-bulletin",
    /// Reference type: a service bulletin.
    REFERENCE_SERVICE_BULLETIN => "reference-service-bulletin",
    /// Reference type: a manufacturer's schedule.
    REFERENCE_MANUFACTURER_SCHEDULE => "reference-manufacturer-schedule",
    /// Reference type: anything else.
    REFERENCE_OTHER => "reference-other",
    /// Log: the lifecycle kinds' heading.
    LOG_VEHICLE_LIFE => "log-vehicle-life",
    /// Lifecycle: a send-out with no shop.
    LIFE_SHOP_REQUIRED => "life-shop-required",
    /// Lifecycle: a disposal with no method.
    LIFE_METHOD_REQUIRED => "life-method-required",
    /// Lifecycle form: the acquisition's section.
    LIFE_ACQUIRED_HEADING => "life-acquired-heading",
    /// Lifecycle form: the send-out's section.
    LIFE_SENT_OUT_HEADING => "life-sent-out-heading",
    /// Lifecycle form: the return's section.
    LIFE_RETURNED_HEADING => "life-returned-heading",
    /// Lifecycle form: the disposal's section.
    LIFE_DISPOSED_HEADING => "life-disposed-heading",
    /// Lifecycle form: who it was bought from.
    LIFE_FROM => "life-from",
    /// Lifecycle form: the shop.
    LIFE_SHOP => "life-shop",
    /// Lifecycle form: who it went to.
    LIFE_TO_WHOM => "life-to-whom",
    /// Lifecycle form: how to reach them.
    LIFE_CONTACT => "life-contact",
    /// Lifecycle form: the price.
    LIFE_PRICE => "life-price",
    /// Lifecycle form: the shop's estimate.
    LIFE_ESTIMATE => "life-estimate",
    /// Lifecycle form: what it cost in the end.
    LIFE_FINAL_COST => "life-final-cost",
    /// Lifecycle form: the work order number.
    LIFE_WORK_ORDER => "life-work-order",
    /// Lifecycle form: when it's due back.
    LIFE_DUE_BACK => "life-due-back",
    /// Lifecycle form: the shipping fold.
    LIFE_SHIPPING => "life-shipping",
    /// Lifecycle form: not shipped.
    LIFE_SHIPPING_NONE => "life-shipping-none",
    /// Lifecycle form: the carrier.
    LIFE_CARRIER => "life-carrier",
    /// Lifecycle form: the tracking number.
    LIFE_TRACKING => "life-tracking",
    /// Lifecycle form: how it was disposed of.
    LIFE_HOW => "life-how",
    /// Lifecycle form: nothing chosen yet.
    LIFE_CHOOSE => "life-choose",
    /// Lifecycle form: a disposal's correction undoing it.
    LIFE_WITHDRAWN => "life-withdrawn",
    /// Lifecycle form: what a return ends; takes `shop` and `date`.
    LIFE_RETURN_OF => "life-return-of",
    /// Lifecycle form: the disposal's confirmation title.
    LIFE_DISPOSE_TITLE => "life-dispose-title",
    /// Lifecycle form: what a disposal means; takes `vehicle`.
    LIFE_DISPOSE_TEXT => "life-dispose-text",
    /// Lifecycle form: save the disposal.
    LIFE_DISPOSE_SAVE => "life-dispose-save",
    /// Timeline: who it was bought from; takes `name`.
    LIFE_SUMMARY_FROM => "life-summary-from",
    /// Timeline: who it went to; takes `name`.
    LIFE_SUMMARY_TO => "life-summary-to",
    /// Timeline: when a send-out is due back; takes `date`.
    LIFE_SUMMARY_DUE_BACK => "life-summary-due-back",
    /// Vehicle page: out for service, with a due date; takes `shop`, `date`, `due`.
    LIFE_BANNER_OUT_DUE => "life-banner-out-due",
    /// Vehicle page: out for service; takes `shop` and `date`.
    LIFE_BANNER_OUT => "life-banner-out",
    /// Vehicle page: how late the return is; takes `days`.
    LIFE_BANNER_LATE => "life-banner-late",
    /// Vehicle page: the shop's estimate; takes `amount`.
    LIFE_BANNER_ESTIMATE => "life-banner-estimate",
    /// Vehicle page: record the return.
    LIFE_RECORD_RETURN => "life-record-return",
    /// Vehicle page: disposed of; takes `how` and `date`.
    LIFE_BANNER_DISPOSED => "life-banner-disposed",
    /// Vehicle page: disposed of to someone; takes `how`, `date`, `name`.
    LIFE_BANNER_DISPOSED_TO => "life-banner-disposed-to",
    /// Vehicle page: what a finalized disposal means.
    LIFE_BANNER_DISPOSED_NOTE => "life-banner-disposed-note",
    /// Vehicle page: a disposal still a draft.
    LIFE_BANNER_DISPOSED_DRAFT => "life-banner-disposed-draft",
    /// Requirements: it applies.
    COMPLIANCE_APPLIES => "compliance-applies",
    /// Requirements: not decided yet.
    COMPLIANCE_UNDER_REVIEW => "compliance-under-review",
    /// Requirements: not applicable with no reason.
    COMPLIANCE_REASON_NEEDED => "compliance-reason-needed",
    /// Requirements: how it's complied with.
    COMPLIANCE_HOW => "compliance-how",
    /// Requirements: what one-time means.
    COMPLIANCE_ONE_TIME_NOTE => "compliance-one-time-note",
    /// Requirements: does it apply?
    COMPLIANCE_APPLIES_QUESTION => "compliance-applies-question",
    /// Requirements: why it doesn't apply.
    COMPLIANCE_WHY_NOT => "compliance-why-not",
    /// Recalls: not found.
    REFERENCE_NOT_FOUND => "reference-not-found",
    /// Recalls: removing one still linked.
    REFERENCE_IN_USE => "reference-in-use",
    /// Recalls: the picker's title.
    REFERENCE_PICKER_TITLE => "reference-picker-title",
    /// Recalls: add a new one.
    REFERENCE_NEW_ONE => "reference-new-one",
    /// Recalls: ones on other vehicles.
    REFERENCE_ALREADY_RECORDED => "reference-already-recorded",
    /// Recalls: the new one's dialog.
    REFERENCE_NEW_TITLE => "reference-new-title",
    /// Recalls: the edit dialog.
    REFERENCE_EDIT_TITLE => "reference-edit-title",
    /// Recalls: its type.
    REFERENCE_TYPE => "reference-type",
    /// Recalls: who issued it.
    REFERENCE_AUTHORITY => "reference-authority",
    /// Recalls: its reference numbers.
    REFERENCE_NUMBERS => "reference-numbers",
    /// Recalls: whose number it is.
    REFERENCE_SCHEME => "reference-scheme",
    /// Recalls: the number.
    REFERENCE_NUMBER => "reference-number",
    /// Recalls: add a number.
    REFERENCE_ANOTHER_NUMBER => "reference-another-number",
    /// Recalls: its title.
    REFERENCE_TITLE => "reference-title",
    /// Recalls: what it's about.
    REFERENCE_DESCRIPTION => "reference-description",
    /// Recalls: the remedy.
    REFERENCE_REMEDY => "reference-remedy",
    /// Recalls: when issued.
    REFERENCE_ISSUED => "reference-issued",
    /// Recalls: when effective.
    REFERENCE_EFFECTIVE => "reference-effective",
    /// Recalls: its revision.
    REFERENCE_REVISION => "reference-revision",
    /// Recalls: applicability as written.
    REFERENCE_APPLIES_TO => "reference-applies-to",
    /// Recalls: its web address.
    REFERENCE_URL => "reference-url",
    /// Recalls: this vehicle's requirement; takes `vehicle`.
    REFERENCE_ON_VEHICLE => "reference-on-vehicle",
    /// Recalls: the requirement's name.
    REFERENCE_REQUIREMENT_NAME => "reference-requirement-name",
    /// Recalls: where its PDF goes.
    REFERENCE_ATTACH_NOTE => "reference-attach-note",
    /// Recalls: a change shows everywhere.
    REFERENCE_EDIT_NOTE => "reference-edit-note",
    /// Recalls: the vehicles linking it.
    REFERENCE_LINKED => "reference-linked",
    /// Recalls: open its web address.
    REFERENCE_OPEN_SOURCE => "reference-open-source",
    /// Recalls: its PDF and photos.
    REFERENCE_FILES => "reference-files",
    /// Recalls: open it.
    REFERENCE_OPEN => "reference-open",
    /// Set up: add a recall or bulletin.
    SCHEDULE_ADD_REFERENCE => "schedule-add-reference",
    /// A button: close.
    ACTION_CLOSE => "action-close",
    /// Setup: view only, for someone whose role doesn't change setup.
    SETUP_VIEW_ONLY_ROLE => "setup-view-only-role",
    /// Schedule: show what still applies.
    SCHEDULE_FILTER_OPEN => "schedule-filter-open",
    /// Schedule: show everything.
    SCHEDULE_FILTER_ALL => "schedule-filter-all",
    /// Schedule: your own requirements.
    SCHEDULE_YOUR_SCHEDULE => "schedule-your-schedule",
    /// Schedule: recalls and bulletins.
    SCHEDULE_RECALLS => "schedule-recalls",
    /// Schedule: how many Open hides; takes `count`.
    SCHEDULE_HIDDEN => "schedule-hidden",
    /// Work log: a task for a recall or bulletin.
    WORK_FROM_RECALL => "work-from-recall",
    /// Settings: the units, formats, and language section.
    SETTINGS_SECTION_UNITS => "settings-section-units",
    /// Settings: the squawk word, due warnings, and due messages section.
    SETTINGS_SECTION_VEHICLES => "settings-section-vehicles",
    /// Settings: the photos section (keeping originals).
    SETTINGS_SECTION_PHOTOS => "settings-section-photos",
    /// Settings: the theme and window section.
    SETTINGS_SECTION_APPEARANCE => "settings-section-appearance",
    /// Settings: the lock and PIN section (a desktop with a PIN).
    SETTINGS_SECTION_LOCK => "settings-section-lock",
    /// Settings: the household defaults section (Admin mode).
    SETTINGS_SECTION_HOUSEHOLD => "settings-section-household",
    /// Settings, on a narrow window: back to the list of sections.
    SETTINGS_BACK => "settings-back",
    /// Type-to-confirm: above the text to type (deleting a vehicle, REBUILD).
    CONFIRM_TYPE => "confirm-type",
    /// The account menu and Settings → Lock and PIN: lock this desktop at once.
    LOCK_NOW => "lock-now",
    /// The account menu on this computer only: export a backup.
    EXPORT_BACKUP_MENU => "export-backup-menu",
    /// Export backup: the dialog's title.
    EXPORT_BACKUP_TITLE => "export-backup-title",
    /// Export backup: what it does.
    EXPORT_BACKUP_INTRO => "export-backup-intro",
    /// Export backup: Admin mode needed first.
    EXPORT_BACKUP_NEEDS_ADMIN => "export-backup-needs-admin",
    /// Export backup: switch to Admin mode.
    EXPORT_BACKUP_ADMIN => "export-backup-admin",
    /// The account menu on this computer only: move the records to a server.
    MOVE_SERVER_MENU => "move-server-menu",
    /// Move to a server: the dialog's title.
    MOVE_SERVER_TITLE => "move-server-title",
    /// Move to a server: what it does.
    MOVE_SERVER_INTRO => "move-server-intro",
    /// Move to a server: Admin mode needed first.
    MOVE_SERVER_NEEDS_ADMIN => "move-server-needs-admin",
    /// Move to a server: the new server's address.
    MOVE_SERVER_ADDRESS => "move-server-address",
    /// Move to a server: the new server's setup code.
    MOVE_SERVER_CODE => "move-server-code",
    /// Move to a server: this computer's records stay.
    MOVE_SERVER_STAYS => "move-server-stays",
    /// Move to a server: start the move.
    MOVE_SERVER_START => "move-server-start",
    /// Move to a server: the address can't be used.
    MOVE_SERVER_BAD_ADDRESS => "move-server-bad-address",
    /// Move to a server: checking the server.
    MOVE_SERVER_CHECKING => "move-server-checking",
    /// Move to a server: making the backup here.
    MOVE_SERVER_MAKING => "move-server-making",
    /// Move to a server: copying the backup.
    MOVE_SERVER_COPYING => "move-server-copying",
    /// Move to a server: sending the backup.
    MOVE_SERVER_SENDING => "move-server-sending",
    /// Move to a server: restoring it there.
    MOVE_SERVER_RESTORING => "move-server-restoring",
    /// Move to a server: keep the app open while it moves.
    MOVE_SERVER_KEEP_OPEN => "move-server-keep-open",
    /// Move to a server: done.
    MOVE_SERVER_DONE => "move-server-done",
    /// Move to a server: reopen to use the server.
    MOVE_SERVER_REOPEN => "move-server-reopen",
    /// Move to a server: moved, but the server wasn't saved as the one to use.
    MOVE_SERVER_SAVE_FAILED => "move-server-save-failed",
    /// Move to a server: the backup here couldn't be made or copied.
    MOVE_SERVER_BACKUP_FAILED => "move-server-backup-failed",
    /// Move to a server: the server didn't answer.
    MOVE_SERVER_UNREACHABLE => "move-server-unreachable",
    /// Move to a server: the server runs another version.
    MOVE_SERVER_OTHER_VERSION => "move-server-other-version",
    /// Move to a server: someone is set up there already.
    MOVE_SERVER_HAS_PEOPLE => "move-server-has-people",
    /// Move to a server: the setup code is wrong.
    MOVE_SERVER_WRONG_CODE => "move-server-wrong-code",
    /// Move to a server: too many wrong codes.
    MOVE_SERVER_TOO_MANY => "move-server-too-many",
    /// Move to a server: the server couldn't restore it.
    MOVE_SERVER_REFUSED => "move-server-refused",
    /// Settings: records left on this computer after a move.
    SETTINGS_SECTION_THIS_COMPUTER => "settings-section-this-computer",
    /// Settings → This computer's records: what they are.
    REMOVE_RECORDS_INTRO => "remove-records-intro",
    /// Settings → This computer's records: start removing.
    REMOVE_RECORDS_START => "remove-records-start",
    /// Settings → This computer's records: remove them.
    REMOVE_RECORDS_CONFIRM => "remove-records-confirm",
    /// Settings → This computer's records: removed.
    REMOVE_RECORDS_DONE => "remove-records-done",
    /// Settings → This computer's records: still in use.
    REMOVE_RECORDS_IN_USE => "remove-records-in-use",
    /// Settings → This computer's records: couldn't remove them.
    REMOVE_RECORDS_FAILED => "remove-records-failed",
    /// Settings → Lock and PIN, beside Lock now.
    LOCK_NOW_NOTE => "lock-now-note",
    /// The timeline's paging bar: which records this page shows. $first, $last, $total (text).
    TIMELINE_RANGE => "timeline-range",
    /// The paging bar: the newer page.
    TIMELINE_NEWER => "timeline-newer",
    /// The paging bar: the older page.
    TIMELINE_OLDER => "timeline-older",
    /// The paging bar: the page size menu's label.
    TIMELINE_PER_PAGE => "timeline-per-page",
    /// The paging bar: the date to jump to.
    TIMELINE_JUMP => "timeline-jump",
    /// The paging bar, for screen readers.
    TIMELINE_PAGES => "timeline-pages",
    /// Under the photos added to a record that isn't saved yet.
    ATTACHMENT_ADDED_ON_SAVE => "attachment-added-on-save",
    /// A scan with more than 100 pages.
    ATTACHMENT_TOO_MANY_PAGES => "attachment-too-many-pages",
    /// + Add: scan a document's pages into one PDF.
    SCAN_CHOICE => "scan-choice",
    /// Under Scan pages in + Add.
    SCAN_CHOICE_HINT => "scan-choice-hint",
    /// The scan sheet's title.
    SCAN_TITLE => "scan-title",
    /// How many pages so far. $count (number).
    SCAN_COUNT => "scan-count",
    /// A page's description for screen readers. $number (number).
    SCAN_PAGE => "scan-page",
    /// Drop a page (for screen readers).
    SCAN_REMOVE_PAGE => "scan-remove-page",
    /// Move a page one place earlier (for screen readers).
    SCAN_EARLIER => "scan-earlier",
    /// Move a page one place later (for screen readers).
    SCAN_LATER => "scan-later",
    /// Take the first page.
    SCAN_FIRST_PAGE => "scan-first-page",
    /// Take another page.
    SCAN_NEXT_PAGE => "scan-next-page",
    /// Under taking a page.
    SCAN_PAGE_HINT => "scan-page-hint",
    /// While pages are read or the PDF is made.
    SCAN_WORKING => "scan-working",
    /// Join the pages. $count (number).
    SCAN_MAKE_PDF => "scan-make-pdf",
    /// Under Where on a log form: save the point as one of your places (#26).
    LOG_SAVE_PLACE => "log-save-place",
    /// The Save as a place dialog's title.
    PLACE_SAVE_HERE_TITLE => "place-save-here-title",
    /// Where the new place is. $where (text): the point, and the town found there.
    PLACE_SAVE_HERE_AT => "place-save-here-at",
    /// A shop's name another shop has.
    SHOP_NAME_TAKEN => "shop-name-taken",
    /// A shop's contact that's empty or too long.
    SHOP_BAD_CONTACT => "shop-bad-contact",
    /// A labor rate that's negative or far too high.
    SHOP_BAD_RATE => "shop-bad-rate",
    /// Settings: the Labor rates section.
    SETTINGS_SECTION_LABOR_RATES => "settings-section-labor-rates",
    /// Above the labor rates. $currency (text): the household's currency code.
    SHOP_RATES_INTRO => "shop-rates-intro",
    /// The household's labor rate's label.
    SHOP_HOUSEHOLD_RATE => "shop-household-rate",
    /// Under the household's rate.
    SHOP_HOUSEHOLD_RATE_HELP => "shop-household-rate-help",
    /// After a rate's box.
    SHOP_PER_HOUR => "shop-per-hour",
    /// No household rate (seen without the right to change it).
    SHOP_RATE_NONE => "shop-rate-none",
    /// A shop without its own rate, or a job priced at the household's rate.
    SHOP_RATE_HOUSEHOLD => "shop-rate-household",
    /// A rate. $amount (text): the amount, with its currency's symbol.
    SHOP_RATE_PER_HOUR => "shop-rate-per-hour",
    /// The shops' heading in Labor rates.
    SHOPS_HEADING => "shops-heading",
    /// No shops yet.
    SHOPS_EMPTY => "shops-empty",
    /// Adds a shop.
    SHOP_ADD => "shop-add",
    /// The add-a-shop dialog's title.
    SHOP_ADD_TITLE => "shop-add-title",
    /// The change-a-shop dialog's title.
    SHOP_EDIT_TITLE => "shop-edit-title",
    /// A shop's name's label.
    SHOP_NAME => "shop-name",
    /// A shop's contact's label.
    SHOP_CONTACT => "shop-contact",
    /// A shop's own rate's label.
    SHOP_OWN_RATE => "shop-own-rate",
    /// Under a shop's own rate.
    SHOP_OWN_RATE_HELP => "shop-own-rate-help",
    /// Asks before removing a shop. $name (text): its name.
    SHOP_REMOVE_TITLE => "shop-remove-title",
    /// What removing a shop does.
    SHOP_REMOVE_TEXT => "shop-remove-text",
    /// A shop that's gone.
    SHOP_NOT_FOUND => "shop-not-found",
    /// The shops suggested under Done by (for screen readers).
    SHOP_SUGGESTIONS => "shop-suggestions",
    /// Fills a task's labor cost from the rate again.
    WORK_USE_RATE => "work-use-rate",
    /// Under labor while the rate fills its cost. $time (text): the labor time; $rate (text): the rate; $source (text): the shop, or the household rate; $cost (text): the cost.
    WORK_RATE_FILLS => "work-rate-fills",
    /// Under labor when a typed cost differs from the rate. As work-rate-fills.
    WORK_RATE_WOULD_BE => "work-rate-would-be",
    /// The viewer's hollow star on a vehicle's own photo (#24).
    MAIN_PHOTO_MAKE => "main-photo-make",
    /// The viewer's gold star on the vehicle's main photo, for whoever may change it.
    MAIN_PHOTO_CLEAR => "main-photo-clear",
    /// The gold star on the main photo, for someone who can't change it.
    MAIN_PHOTO_IS => "main-photo-is",
    /// A household role whose name isn't known yet.
    ROLE_CUSTOM => "role-custom",
    /// Nav and title: Manage → Roles (#091).
    NAV_ROLES => "nav-roles",
    /// Roles: what they are.
    HOUSEHOLD_ROLES_INTRO => "household-roles-intro",
    /// Roles: a built-in role's line in the list.
    HOUSEHOLD_ROLES_BUILT_IN => "household-roles-built-in",
    /// Roles: the Admin's line in the list.
    HOUSEHOLD_ROLES_EVERYTHING => "household-roles-everything",
    /// Roles: how many people hold a role. $count (number).
    HOUSEHOLD_ROLES_HOLDERS => "household-roles-holders",
    /// Roles: the add button.
    HOUSEHOLD_ROLES_ADD => "household-roles-add",
    /// Roles: a new role's starting name.
    HOUSEHOLD_ROLES_NEW => "household-roles-new",
    /// Roles: under the list.
    HOUSEHOLD_ROLES_NOTE => "household-roles-note",
    /// Roles: nothing chosen.
    HOUSEHOLD_ROLES_SELECT_HINT => "household-roles-select-hint",
    /// Roles: back to the list on a phone.
    HOUSEHOLD_ROLES_BACK => "household-roles-back",
    /// Roles: the Driver-level permissions' heading.
    HOUSEHOLD_ROLES_DRIVER_LEVEL => "household-roles-driver-level",
    /// Roles: the Maintainer-level permissions' heading.
    HOUSEHOLD_ROLES_MAINTAINER_LEVEL => "household-roles-maintainer-level",
    /// Roles: the Admin role's detail.
    HOUSEHOLD_ROLES_ADMIN_ALL => "household-roles-admin-all",
    /// Roles: under a built-in role.
    HOUSEHOLD_ROLES_FIXED => "household-roles-fixed",
    /// Roles: under a household role, for someone who can't change it.
    HOUSEHOLD_ROLES_READ_ONLY => "household-roles-read-only",
    /// Roles: the modes a role's holders can pick. $modes (text): e.g. "Driver and Maintainer".
    HOUSEHOLD_ROLES_MODES => "household-roles-modes",
    /// Roles: who holds it. $people (text): e.g. "2 people".
    HOUSEHOLD_ROLES_HELD_BY => "household-roles-held-by",
    /// Roles: saved.
    HOUSEHOLD_ROLES_SAVED => "household-roles-saved",
    /// Roles: the delete button.
    HOUSEHOLD_ROLES_DELETE => "household-roles-delete",
    /// Roles: confirming a delete. $name (text).
    HOUSEHOLD_ROLES_DELETE_TITLE => "household-roles-delete-title",
    /// Roles: what deleting does.
    HOUSEHOLD_ROLES_DELETE_NOTE => "household-roles-delete-note",
    /// Roles: the role is gone.
    HOUSEHOLD_ROLES_NOT_FOUND => "household-roles-not-found",
    /// Roles: a role was refused for holding an Admin permission.
    HOUSEHOLD_ROLES_ADMIN_ONLY => "household-roles-admin-only",
    /// A permission: viewing.
    PERMISSION_VIEW => "permission-view",
    /// A permission.
    PERMISSION_LOG_FUEL => "permission-log-fuel",
    /// A permission.
    PERMISSION_LOG_READING => "permission-log-reading",
    /// A permission.
    PERMISSION_OPEN_SQUAWK => "permission-open-squawk",
    /// A permission.
    PERMISSION_LOG_MAINTENANCE => "permission-log-maintenance",
    /// A permission.
    PERMISSION_DISPOSITION_SQUAWK => "permission-disposition-squawk",
    /// A permission.
    PERMISSION_CONFIGURE => "permission-configure",
    /// A permission.
    PERMISSION_MANAGE_EVENTS => "permission-manage-events",
    /// A permission.
    PERMISSION_KEEP_ORIGINALS => "permission-keep-originals",
    /// A permission.
    PERMISSION_MANAGE_DOCUMENTS => "permission-manage-documents",
    /// A permission.
    PERMISSION_SEND_OUT => "permission-send-out",
    /// A permission.
    PERMISSION_EXPORT_VEHICLE => "permission-export-vehicle",
    /// Error: an Admin-mode PIN isn't 6 to 12 digits.
    ADMIN_PIN_INVALID => "admin-pin-invalid",
    /// Error: the Admin-mode PIN was wrong.
    WRONG_PIN => "wrong-pin",
    /// Field label: the Admin-mode PIN.
    FIELD_PIN => "field-pin",
    /// Admin mode dialog, for someone with a PIN. $minutes (number): Admin mode's idle limit.
    ADMIN_DIALOG_TEXT_PIN => "admin-dialog-text-pin",
    /// Account menu: choosing how to enter Admin mode.
    ACCOUNT_ADMIN_PIN => "account-admin-pin",
    /// Dialog title: how to enter Admin mode.
    ADMIN_PIN_TITLE => "admin-pin-title",
    /// Under the choice.
    ADMIN_PIN_NOTE => "admin-pin-note",
    /// Choice: enter Admin mode with the password.
    ADMIN_PIN_USE_PASSWORD => "admin-pin-use-password",
    /// Choice: enter Admin mode with a PIN.
    ADMIN_PIN_USE_PIN => "admin-pin-use-pin",
    /// Field: the new PIN.
    ADMIN_PIN_NEW => "admin-pin-new",
    /// Field: the new PIN again.
    ADMIN_PIN_REPEAT => "admin-pin-repeat",
    /// Error: the two PINs differ.
    ADMIN_PIN_MISMATCH => "admin-pin-mismatch",
    /// Field: the password, to confirm the change.
    ADMIN_PIN_CONFIRM_PASSWORD => "admin-pin-confirm-password",
    /// Done.
    ADMIN_PIN_SAVED => "admin-pin-saved",
    /// Error: not an email address.
    EMAIL_NOT_AN_ADDRESS => "email-not-an-address",
    /// Error: an email address is too long.
    EMAIL_TOO_LONG => "email-too-long",
    /// Error: someone else has that email address.
    EMAIL_TAKEN => "email-taken",
    /// The test email's subject.
    EMAIL_TEST_SUBJECT => "email-test-subject",
    /// The test email's text. $name (text): the Admin's display name.
    EMAIL_TEST_BODY => "email-test-body",
    /// The reset email's subject.
    EMAIL_RESET_SUBJECT => "email-reset-subject",
    /// The reset email's text. $name (text): the person's display name; $username (text): their username; $minutes (number): how long the link works; $link (text): the link.
    EMAIL_RESET_BODY => "email-reset-body",
    /// Settings → Household: the email section's heading.
    SETTINGS_EMAIL => "settings-email",
    /// Email is set up. $server (text): host:port; $security (text): STARTTLS or TLS; $from (text): the sender.
    EMAIL_SET_UP => "email-set-up",
    /// Where email links point. $url (text): `VEHICLEMANAGER_BASE_URL`.
    EMAIL_LINKS_GO_TO => "email-links-go-to",
    /// Email is set up but has no base URL.
    EMAIL_NO_BASE_URL => "email-no-base-url",
    /// Email isn't set up.
    EMAIL_OFF => "email-off",
    /// Email is set up wrongly.
    EMAIL_BROKEN => "email-broken",
    /// Button: send a test email to the Admin.
    EMAIL_SEND_TEST => "email-send-test",
    /// The test email was sent. $address (text): where.
    EMAIL_TEST_SENT => "email-test-sent",
    /// The Admin has no address for the test.
    EMAIL_TEST_NO_ADDRESS => "email-test-no-address",
    /// The test email couldn't be sent.
    EMAIL_TEST_FAILED => "email-test-failed",
    /// Field label: an email address.
    FIELD_EMAIL => "field-email",
    /// Account menu: your email address.
    ACCOUNT_EMAIL => "account-email",
    /// Users: a person's email address button.
    USERS_EMAIL => "users-email",
    /// Dialog title: an email address.
    EMAIL_FORM_TITLE => "email-form-title",
    /// Under the email address field.
    EMAIL_FORM_NOTE => "email-form-note",
    /// Forgot your password, when email is set up.
    RECOVERY_SUBTITLE_EMAIL => "recovery-subtitle-email",
    /// Field label: a username or an email address.
    FIELD_USERNAME_OR_EMAIL => "field-username-or-email",
    /// After asking for a reset, when email is set up. $minutes (number): how long the link works.
    RECOVERY_EMAIL_SENT => "recovery-email-sent",
    /// The reset link's page title.
    RESET_TITLE => "reset-title",
    /// The reset link's page subtitle.
    RESET_SUBTITLE => "reset-subtitle",
    /// Error: the reset link was used or has expired.
    RESET_LINK_WRONG => "reset-link-wrong",
    /// The new-user email's subject.
    EMAIL_NEW_USER_SUBJECT => "email-new-user-subject",
    /// The new-user email's text. $name (text): the new person's display name; $admin (text): the Admin's; $username (text): the new username; $minutes (number): how long the link works; $link (text): the link.
    EMAIL_NEW_USER_BODY => "email-new-user-body",
    /// Add user: under the optional email address. $minutes (number): how long the link works.
    USERS_ADD_EMAIL_NOTE => "users-add-email-note",
    /// Dialog title: the new-user link was sent.
    USERS_LINK_SENT_TITLE => "users-link-sent-title",
    /// The new-user link was sent. $address (text): where; $minutes (number): how long it works.
    USERS_LINK_SENT => "users-link-sent",
    /// Users: send the new-user link again.
    USERS_SEND_LINK => "users-send-link",
    /// Error: the new-user link couldn't be sent.
    USERS_LINK_NOT_SENT => "users-link-not-sent",
    /// The new-user link's page title.
    NEW_USER_TITLE => "new-user-title",
    /// The new-user link's page subtitle.
    NEW_USER_SUBTITLE => "new-user-subtitle",
    /// Error: the new-user link was used or has expired.
    NEW_USER_LINK_WRONG => "new-user-link-wrong",
    /// The chart's label on the latest stretch. $value (text): its figure.
    FUEL_CHART_LAST => "fuel-chart-last",
    /// The chart's label on the best stretch. $value (text): its figure.
    FUEL_CHART_BEST => "fuel-chart-best",
    /// Hovering a gap in the chart: a stretch that doesn't count.
    FUEL_CHART_GAP => "fuel-chart-gap",
    /// The Reports screen's Household costs heading.
    REPORTS_COSTS => "reports-costs",
    /// The year chips' group label (for screen readers).
    REPORTS_YEARS => "reports-years",
    /// The Household costs toggle: show the table.
    REPORTS_SHOW_TABLE => "reports-show-table",
    /// The Household costs toggle: show the chart.
    REPORTS_SHOW_CHART => "reports-show-chart",
    /// Household costs' column: the vehicle.
    REPORTS_VEHICLE => "reports-vehicle",
    /// A running cost: fuel.
    REPORTS_FUEL => "reports-fuel",
    /// A running cost: maintenance and repairs (parts and labor).
    REPORTS_WORK => "reports-work",
    /// A running cost: send-outs.
    REPORTS_SEND_OUTS => "reports-send-outs",
    /// Household costs' column: the total.
    REPORTS_TOTAL => "reports-total",
    /// Household costs' column: the distance (or hours) in the year.
    REPORTS_DISTANCE => "reports-distance",
    /// Household costs' column: running cost per mile.
    REPORTS_PER_MILE => "reports-per-mile",
    /// Household costs' column: running cost per kilometer.
    REPORTS_PER_KM => "reports-per-km",
    /// A running cost per hour, for an hour meter. $value (text): the amount.
    REPORTS_PER_HOUR => "reports-per-hour",
    /// Hours run in the year. $value (text): the hours.
    REPORTS_HOURS => "reports-hours",
    /// Household costs' totals row.
    REPORTS_ALL => "reports-all",
    /// Beside an archived (retired or disposed) vehicle's name.
    REPORTS_ARCHIVED => "reports-archived",
    /// Costs in another currency, on their own line. $currency (text): its code; $vehicle (text): the vehicle; $amount (text): the total.
    REPORTS_OTHER => "reports-other",
    /// Household costs' note under the table.
    REPORTS_PRICES_APART => "reports-prices-apart",
    /// Household costs with no vehicles.
    REPORTS_NONE => "reports-none",
    /// Household costs couldn't be loaded.
    REPORTS_UNAVAILABLE => "reports-unavailable",
    /// The Household costs chart's description (for screen readers).
    REPORTS_CHART_LABEL => "reports-chart-label",
    /// Hovering a bar's part. $category (text): fuel, …; $amount (text): the amount.
    REPORTS_SEGMENT => "reports-segment",
    /// A vehicle's report: back to Household costs.
    REPORTS_BACK => "reports-back",
    /// A vehicle's report: its costs.
    REPORTS_COSTS_TAB => "reports-costs-tab",
    /// A vehicle's report: its fuel prices, spend, and economy.
    REPORTS_FUEL_TRENDS => "reports-fuel-trends",
    /// A vehicle's report: its service history, to print.
    REPORTS_HISTORY => "reports-history",
    /// This year, not over yet. $year (text): the year.
    REPORTS_SO_FAR => "reports-so-far",
    /// A vehicle's costs table: the year column.
    REPORTS_YEAR => "reports-year",
    /// A vehicle's costs table: how many records in the year.
    REPORTS_RECORDS => "reports-records",
    /// A vehicle's costs: what owning it cost.
    REPORTS_OWNERSHIP => "reports-ownership",
    /// Ownership: when it was bought, and for how much.
    REPORTS_BOUGHT => "reports-bought",
    /// Ownership: running costs over every year.
    REPORTS_RUNNING_SINCE => "reports-running-since",
    /// Ownership: when it was sold, and for how much.
    REPORTS_SOLD => "reports-sold",
    /// Ownership: the distance (or hours) from the first reading to the last.
    REPORTS_DISTANCE_ALL => "reports-distance-all",
    /// Ownership: running costs per mile.
    REPORTS_OWN_PER_MILE => "reports-own-per-mile",
    /// Ownership: running costs per kilometer.
    REPORTS_OWN_PER_KM => "reports-own-per-km",
    /// Ownership: running costs per hour, for an hour meter.
    REPORTS_OWN_PER_HOUR => "reports-own-per-hour",
    /// Ownership's note.
    REPORTS_PURCHASE_APART => "reports-purchase-apart",
    /// A vehicle's costs with no records.
    REPORTS_NO_COSTS => "reports-no-costs",
    /// The columns chart's description (for screen readers).
    REPORTS_COLUMNS_LABEL => "reports-columns-label",
    /// A year's costs in another currency. $currency (text): its code; $year (text): the year; $amount (text): the total.
    REPORTS_OTHER_YEAR => "reports-other-year",
    /// Fuel trends' period: the last 12 months.
    REPORTS_PERIOD_YEAR => "reports-period-year",
    /// Fuel trends' period: the last 2 years.
    REPORTS_PERIOD_TWO_YEARS => "reports-period-two-years",
    /// Fuel trends' period: every fill-up.
    REPORTS_PERIOD_ALL => "reports-period-all",
    /// Fuel trends' price chart. $unit (text): gal, L, ….
    REPORTS_PRICE => "reports-price",
    /// Fuel trends' spend chart.
    REPORTS_SPEND => "reports-spend",
    /// Spend by month's table: the amount column.
    REPORTS_SPEND_COLUMN => "reports-spend-column",
    /// Spend by month's table: the month column.
    REPORTS_MONTH => "reports-month",
    /// Spend by month's table: the fuel column.
    REPORTS_VOLUME => "reports-volume",
    /// Spend by month's table: the fill-ups column.
    REPORTS_FILLS => "reports-fills",
    /// How many fill-ups. $count (number).
    REPORTS_FILL_COUNT => "reports-fill-count",
    /// Fuel trends' economy bars. $unit (text): mpg, ….
    REPORTS_ECONOMY_YEARS => "reports-economy-years",
    /// Fuel trends with nothing to chart.
    REPORTS_NO_FILLS => "reports-no-fills",
    /// Economy by year with nothing to show.
    REPORTS_NO_ECONOMY => "reports-no-economy",
    /// Fuel trends' note on fill-ups in another currency. $count (number).
    REPORTS_FUEL_OTHER => "reports-fuel-other",
    /// Service history: the year picker's first choice.
    REPORTS_A_YEAR => "reports-a-year",
    /// Service history: from one date to another.
    REPORTS_CUSTOM_DATES => "reports-custom-dates",
    /// Service history's custom dates: the first day.
    REPORTS_FROM => "reports-from",
    /// Service history's custom dates: the last day.
    REPORTS_TO => "reports-to",
    /// Service history: what the page includes.
    REPORTS_INCLUDE => "reports-include",
    /// Service history: include costs.
    REPORTS_COSTS_TICK => "reports-costs-tick",
    /// Service history: include parts.
    REPORTS_PARTS_TICK => "reports-parts-tick",
    /// Service history: include fuel-ups.
    REPORTS_FUEL_TICK => "reports-fuel-tick",
    /// Service history: include notes.
    REPORTS_NOTES_TICK => "reports-notes-tick",
    /// Service history: print it, or save it as a PDF.
    REPORTS_PRINT => "reports-print",
    /// Service history with nothing to list.
    REPORTS_NO_HISTORY => "reports-no-history",
    /// Service history's totals.
    REPORTS_TOTALS => "reports-totals",
    /// Service history: how many records. $count (number).
    REPORTS_RECORD_COUNT => "reports-record-count",
    /// Service history's totals in another currency. $currency (text): its code; $amount (text): the total.
    REPORTS_OTHER_TOTAL => "reports-other-total",
    /// The printed history's heading. $vehicle (text): its name.
    REPORTS_HISTORY_OF => "reports-history-of",
    /// The vehicle page's Export menu button.
    EXPORT_MENU => "export-menu",
    /// The Export menu: the vehicle's whole file.
    EXPORT_VEHICLE_FILE => "export-vehicle-file",
    /// The export dialog's title. $vehicle (text): its name.
    EXPORT_TITLE => "export-title",
    /// The export dialog: what the file holds.
    EXPORT_INTRO => "export-intro",
    /// The export dialog's option: the photos and PDFs.
    EXPORT_FILES => "export-files",
    /// The export dialog: what leaving the files out does.
    EXPORT_FILES_NOTE => "export-files-note",
    /// The export dialog's option: the photos as taken.
    EXPORT_ORIGINALS => "export-originals",
    /// The export dialog: why originals are off.
    EXPORT_ORIGINALS_NOTE => "export-originals-note",
    /// The export dialog's option: map points.
    EXPORT_COORDINATES => "export-coordinates",
    /// The export dialog: what leaving coordinates out does.
    EXPORT_COORDINATES_NOTE => "export-coordinates-note",
    /// The export dialog's button.
    EXPORT_ACTION => "export-action",
    /// The export dialog while the file is made.
    EXPORT_BUSY => "export-busy",
    /// The export dialog: the file was saved. $name (text): its name.
    EXPORT_SAVED => "export-saved",
    /// The export dialog: files that weren't there. $count (number).
    EXPORT_LEFT_OUT => "export-left-out",
    /// The export dialog: the file isn't encrypted.
    EXPORT_KEEP_SAFE => "export-keep-safe",
    /// The export dialog: the person may not export the vehicle.
    EXPORT_NOT_ALLOWED => "export-not-allowed",
    /// The export dialog: the vehicle is gone.
    EXPORT_NOT_FOUND => "export-not-found",
    /// The export dialog: the file couldn't be made.
    EXPORT_UNAVAILABLE => "export-unavailable",
    /// The export dialog: the file couldn't be saved.
    EXPORT_SAVE_FAILED => "export-save-failed",
    /// The Export menu: the fuel-ups spreadsheet.
    EXPORT_FUEL_UPS => "export-fuel-ups",
    /// The Export menu: the jobs spreadsheet (a row per task).
    EXPORT_JOBS => "export-jobs",
    /// The Export menu: the costs-by-year spreadsheet.
    EXPORT_COSTS => "export-costs",
    /// The Export menu: a spreadsheet is being made.
    EXPORT_SHEET_BUSY => "export-sheet-busy",
    /// The Export menu: the vehicle's records couldn't be loaded.
    EXPORT_SHEET_UNAVAILABLE => "export-sheet-unavailable",
    /// A spreadsheet file's name: the word for fuel-ups ("Test truck fuel-ups 2026-12-13.csv").
    CSV_FILE_FUEL_UPS => "csv-file-fuel-ups",
    /// A spreadsheet file's name: the word for jobs.
    CSV_FILE_JOBS => "csv-file-jobs",
    /// A spreadsheet file's name: the word for costs.
    CSV_FILE_COSTS => "csv-file-costs",
    /// A spreadsheet heading: the local date.
    CSV_DATE => "csv-date",
    /// A spreadsheet heading: the local time.
    CSV_TIME => "csv-time",
    /// A spreadsheet heading: the time zone the date and time are in.
    CSV_ZONE => "csv-zone",
    /// A spreadsheet heading. $unit (text): the distance unit, e.g. mi.
    CSV_ODOMETER => "csv-odometer",
    /// A spreadsheet heading. $unit (text): the hours unit, h.
    CSV_HOUR_METER => "csv-hour-meter",
    /// A spreadsheet heading. $unit (text): the volume unit, e.g. gal.
    CSV_FUEL => "csv-fuel",
    /// A spreadsheet heading: what a fill-up cost.
    CSV_COST => "csv-cost",
    /// A spreadsheet heading: the amounts' currency code.
    CSV_CURRENCY => "csv-currency",
    /// A spreadsheet heading. $unit (text): the volume unit, e.g. gal.
    CSV_PRICE => "csv-price",
    /// A spreadsheet heading: the tank was filled to full.
    CSV_FULL => "csv-full",
    /// A spreadsheet heading: an earlier fill-up wasn't logged.
    CSV_MISSED => "csv-missed",
    /// A spreadsheet heading: the share of highway driving.
    CSV_HIGHWAY => "csv-highway",
    /// A spreadsheet heading: the share spent towing.
    CSV_TOWING => "csv-towing",
    /// A spreadsheet heading: the share spent hauling.
    CSV_HAULING => "csv-hauling",
    /// A spreadsheet heading. $unit (text): the economy unit, e.g. mpg.
    CSV_ECONOMY => "csv-economy",
    /// A spreadsheet heading: the record's notes.
    CSV_NOTES => "csv-notes",
    /// A spreadsheet cell: yes.
    CSV_YES => "csv-yes",
    /// A spreadsheet cell: no.
    CSV_NO => "csv-no",
    /// A spreadsheet heading: maintenance or repair.
    CSV_KIND => "csv-kind",
    /// A spreadsheet heading: who did the job.
    CSV_DONE_BY => "csv-done-by",
    /// A spreadsheet heading: what was done.
    CSV_TASK => "csv-task",
    /// A spreadsheet heading. $unit (text): the hours unit, h.
    CSV_LABOR_TIME => "csv-labor-time",
    /// A spreadsheet heading: what the labor cost.
    CSV_LABOR_COST => "csv-labor-cost",
    /// A spreadsheet heading: the task's parts, in one cell.
    CSV_PARTS => "csv-parts",
    /// A spreadsheet heading: what the task's parts cost.
    CSV_PARTS_COST => "csv-parts-cost",
    /// A part in a spreadsheet's Parts cell. $description (text), $quantity (text): e.g. 5.5.
    CSV_PART => "csv-part",
    /// A part with its part number. $description (text), $number (text), $quantity (text).
    CSV_PART_NUMBERED => "csv-part-numbered",
    /// A spreadsheet heading: the year.
    CSV_YEAR => "csv-year",
    /// A spreadsheet heading. $unit (text): the distance unit, or h for an hour meter.
    CSV_DISTANCE => "csv-distance",
    /// A spreadsheet heading. $unit (text): mi, km, or h.
    CSV_COST_PER => "csv-cost-per",
    /// Importing fuel-ups: no column holds the date.
    FUEL_IMPORT_NEED_DATE => "fuel-import-need-date",
    /// Importing fuel-ups: no column holds the amount of fuel.
    FUEL_IMPORT_NEED_FUEL => "fuel-import-need-fuel",
    /// Importing fuel-ups: two columns were set to hold the same thing.
    FUEL_IMPORT_TWICE => "fuel-import-twice",
    /// Importing fuel-ups, a row's problem: its date is empty.
    FUEL_IMPORT_NO_DATE => "fuel-import-no-date",
    /// Importing fuel-ups, a row's problem: the date can't be read.
    FUEL_IMPORT_BAD_DATE => "fuel-import-bad-date",
    /// Importing fuel-ups, a row's problem: the time can't be read.
    FUEL_IMPORT_BAD_TIME => "fuel-import-bad-time",
    /// Importing fuel-ups, a row's problem: an unknown time zone.
    FUEL_IMPORT_BAD_ZONE => "fuel-import-bad-zone",
    /// Importing fuel-ups, a row's problem: an unknown currency.
    FUEL_IMPORT_BAD_CURRENCY => "fuel-import-bad-currency",
    /// Importing fuel-ups, a row's problem: the amount of fuel is empty or zero.
    FUEL_IMPORT_NO_FUEL => "fuel-import-no-fuel",
    /// Importing fuel-ups, a row's problem: a cell that should be a number isn't.
    FUEL_IMPORT_BAD_NUMBER => "fuel-import-bad-number",
    /// Importing fuel-ups, a row's problem: a cell that should be yes or no isn't.
    FUEL_IMPORT_BAD_YES_NO => "fuel-import-bad-yes-no",
    /// Importing fuel-ups, a row's problem: a share that isn't 0–100 %.
    FUEL_IMPORT_BAD_PERCENT => "fuel-import-bad-percent",
    /// Importing fuel-ups, a row's problem: the coordinates can't be read.
    FUEL_IMPORT_BAD_COORDINATES => "fuel-import-bad-coordinates",
    /// Importing fuel-ups, a row's problem: a fuel-up on the same day with the same reading is
    /// already here.
    FUEL_IMPORT_ALREADY_HERE => "fuel-import-already-here",
    /// Importing fuel-ups, a row's problem: no place, and none chosen for rows without one.
    FUEL_IMPORT_NO_PLACE => "fuel-import-no-place",
    /// Importing fuel-ups, a row's problem: no town by that name in the place data, and none
    /// chosen for rows without one.
    FUEL_IMPORT_PLACE_NOT_FOUND => "fuel-import-place-not-found",
    /// Importing fuel-ups: the heading of the column saying why a row wasn't imported.
    FUEL_IMPORT_WHY_HEADING => "fuel-import-why-heading",
    /// Importing fuel-ups: the file is over the size limit.
    FUEL_IMPORT_TOO_LARGE => "fuel-import-too-large",
    /// Importing fuel-ups: the file has more rows than may be imported at once.
    FUEL_IMPORT_TOO_MANY_ROWS => "fuel-import-too-many-rows",
    /// Importing fuel-ups: the file isn't CSV or a spreadsheet that can be read.
    FUEL_IMPORT_UNREADABLE => "fuel-import-unreadable",
    /// Importing fuel-ups: the sheet has headings but no rows.
    FUEL_IMPORT_EMPTY => "fuel-import-empty",
    /// Importing fuel-ups: the vehicle's columns don't hold everything needed yet.
    FUEL_IMPORT_COLUMNS_MISSING => "fuel-import-columns-missing",
    /// Importing fuel-ups: the Fuel tab's button.
    FUEL_IMPORT_BUTTON => "fuel-import-button",
    /// Importing fuel-ups: the panel's heading.
    FUEL_IMPORT_HEADING => "fuel-import-heading",
    /// Importing fuel-ups: what it takes.
    FUEL_IMPORT_INTRO => "fuel-import-intro",
    /// Importing fuel-ups: choosing the file.
    FUEL_IMPORT_PICK => "fuel-import-pick",
    /// Importing fuel-ups: what file.
    FUEL_IMPORT_PICK_HINT => "fuel-import-pick-hint",
    /// Importing fuel-ups: while the file is sent and read.
    FUEL_IMPORT_READING => "fuel-import-reading",
    /// Importing fuel-ups: which step; takes `step` (number).
    FUEL_IMPORT_STEP => "fuel-import-step",
    /// Importing fuel-ups: how many rows the sheet has; takes `count` (number).
    FUEL_IMPORT_ROWS_IN_FILE => "fuel-import-rows-in-file",
    /// Importing fuel-ups: the workbook's sheet to read.
    FUEL_IMPORT_SHEET => "fuel-import-sheet",
    /// Importing fuel-ups: the columns table's heading for the file's column.
    FUEL_IMPORT_COLUMN => "fuel-import-column",
    /// Importing fuel-ups: the columns table's heading for the first values.
    FUEL_IMPORT_FIRST_VALUES => "fuel-import-first-values",
    /// Importing fuel-ups: the columns table's heading for what each column is.
    FUEL_IMPORT_AS => "fuel-import-as",
    /// Importing fuel-ups: the columns table's heading for the column's unit.
    FUEL_IMPORT_UNIT => "fuel-import-unit",
    /// Importing fuel-ups: a unit left as the person's own.
    FUEL_IMPORT_UNIT_MINE => "fuel-import-unit-mine",
    /// Importing fuel-ups: the settings for every row.
    FUEL_IMPORT_EVERY_ROW => "fuel-import-every-row",
    /// Importing fuel-ups: the order the dates are written in.
    FUEL_IMPORT_DATES => "fuel-import-dates",
    /// Importing fuel-ups: the date order is the only one the dates read in.
    FUEL_IMPORT_ORDER_FOUND => "fuel-import-order-found",
    /// Importing fuel-ups: the dates read in more than one order.
    FUEL_IMPORT_ORDER_ASK => "fuel-import-order-ask",
    /// Importing fuel-ups: a date order.
    FUEL_IMPORT_ORDER_MDY => "fuel-import-order-mdy",
    /// Importing fuel-ups: a date order.
    FUEL_IMPORT_ORDER_DMY => "fuel-import-order-dmy",
    /// Importing fuel-ups: a date order.
    FUEL_IMPORT_ORDER_YMD => "fuel-import-order-ymd",
    /// Importing fuel-ups: the currency for rows without one.
    FUEL_IMPORT_CURRENCY => "fuel-import-currency",
    /// Importing fuel-ups: whether fill-ups are to full unless a column says.
    FUEL_IMPORT_FULL => "fuel-import-full",
    /// Importing fuel-ups: the time for rows with only a date.
    FUEL_IMPORT_TIME => "fuel-import-time",
    /// Importing fuel-ups: which time zone the times are in.
    FUEL_IMPORT_TIME_NOTE => "fuel-import-time-note",
    /// Importing fuel-ups: the place for rows with none.
    FUEL_IMPORT_PLACE => "fuel-import-place",
    /// Importing fuel-ups: no place for those rows (they're not imported).
    FUEL_IMPORT_PLACE_NONE => "fuel-import-place-none",
    /// Importing fuel-ups: typing a town for those rows.
    FUEL_IMPORT_PLACE_TYPED => "fuel-import-place-typed",
    /// Importing fuel-ups, what a column is: nothing.
    FUEL_IMPORT_KIND_IGNORE => "fuel-import-kind-ignore",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_DATE => "fuel-import-kind-date",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_TIME => "fuel-import-kind-time",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_DATE_TIME => "fuel-import-kind-date-time",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_ZONE => "fuel-import-kind-zone",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_FUEL => "fuel-import-kind-fuel",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_COST => "fuel-import-kind-cost",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_PRICE => "fuel-import-kind-price",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_CURRENCY => "fuel-import-kind-currency",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_FULL => "fuel-import-kind-full",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_MISSED => "fuel-import-kind-missed",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_HIGHWAY => "fuel-import-kind-highway",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_TOWING => "fuel-import-kind-towing",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_HAULING => "fuel-import-kind-hauling",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_NOTES => "fuel-import-kind-notes",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_PLACE_NAME => "fuel-import-kind-place-name",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_CITY => "fuel-import-kind-city",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_REGION => "fuel-import-kind-region",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_COUNTRY => "fuel-import-kind-country",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_CITY_REGION => "fuel-import-kind-city-region",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_LATITUDE => "fuel-import-kind-latitude",
    /// Importing fuel-ups, what a column is.
    FUEL_IMPORT_KIND_LONGITUDE => "fuel-import-kind-longitude",
    /// Importing fuel-ups: while the rows are checked.
    FUEL_IMPORT_CHECKING => "fuel-import-checking",
    /// Importing fuel-ups: how many are ready; takes `count` (number).
    FUEL_IMPORT_READY => "fuel-import-ready",
    /// Importing fuel-ups: the dates the ready ones span; takes `first` and `last`.
    FUEL_IMPORT_SPAN => "fuel-import-span",
    /// Importing fuel-ups: places matched; takes `found` and `count` (numbers).
    FUEL_IMPORT_PLACES_FOUND => "fuel-import-places-found",
    /// Importing fuel-ups: a place as written and what it matched; takes `text`, `place`, and `count` (number).
    FUEL_IMPORT_PLACE_ROWS => "fuel-import-place-rows",
    /// Importing fuel-ups: a place as written that wasn't found.
    FUEL_IMPORT_PLACE_MISSING => "fuel-import-place-missing",
    /// Importing fuel-ups: how many rows won't go in; takes `count` (number).
    FUEL_IMPORT_WONT => "fuel-import-wont",
    /// Importing fuel-ups: a row that won't go in; takes `row` (number) and `why`.
    FUEL_IMPORT_ROW => "fuel-import-row",
    /// Importing fuel-ups: rows in a run that won't go in; takes `first`, `last` (numbers), and `why`.
    FUEL_IMPORT_ROWS => "fuel-import-rows",
    /// Importing fuel-ups: the column at fault; takes `column`.
    FUEL_IMPORT_IN_COLUMN => "fuel-import-in-column",
    /// Importing fuel-ups: correcting a row by hand.
    FUEL_IMPORT_FIX => "fuel-import-fix",
    /// Importing fuel-ups: the row being corrected; takes `row` (number).
    FUEL_IMPORT_FIX_HEADING => "fuel-import-fix-heading",
    /// Importing fuel-ups: checking a corrected row.
    FUEL_IMPORT_CHECK_AGAIN => "fuel-import-check-again",
    /// Importing fuel-ups: how many rows were corrected by hand; takes `count` (number).
    FUEL_IMPORT_FIXED => "fuel-import-fixed",
    /// Importing fuel-ups: the import button; takes `count` (number).
    FUEL_IMPORT_ACTION => "fuel-import-action",
    /// Importing fuel-ups: while they're written.
    FUEL_IMPORT_IMPORTING => "fuel-import-importing",
    /// Importing fuel-ups: done; takes `count` (number).
    FUEL_IMPORT_DONE => "fuel-import-done",
    /// Importing fuel-ups: where they are now.
    FUEL_IMPORT_DONE_NOTE => "fuel-import-done-note",
    /// Importing fuel-ups: saving the rows not imported; takes `count` (number).
    FUEL_IMPORT_DOWNLOAD => "fuel-import-download",
    /// Importing fuel-ups: what the rows-not-imported file holds.
    FUEL_IMPORT_DOWNLOAD_NOTE => "fuel-import-download-note",
    /// Importing fuel-ups: the rows-not-imported file's name, without `.csv`; takes `vehicle`.
    FUEL_IMPORT_FILE_NAME => "fuel-import-file-name",
    /// Importing fuel-ups: the rows-not-imported file was saved.
    FUEL_IMPORT_SAVED => "fuel-import-saved",
    /// Importing fuel-ups: the rows-not-imported file couldn't be saved.
    FUEL_IMPORT_SAVE_FAILED => "fuel-import-save-failed",
    /// Importing fuel-ups: closing the panel, back to the Fuel tab.
    FUEL_IMPORT_OPEN_FUEL => "fuel-import-open-fuel",
    /// Importing fuel-ups: refused.
    FUEL_IMPORT_NOT_ALLOWED => "fuel-import-not-allowed",
    /// Importing fuel-ups: the vehicle isn't there.
    FUEL_IMPORT_NO_SUCH_VEHICLE => "fuel-import-no-such-vehicle",
    /// Navigation: backing up and importing (the household's Admin).
    NAV_BACKUP => "nav-backup",
    /// Backup and import: importing a vehicle's file.
    IMPORT_HEADING => "import-heading",
    /// Backup and import: what importing does.
    IMPORT_INTRO => "import-intro",
    /// Backup and import: choose the file.
    IMPORT_PICK => "import-pick",
    /// Backup and import: where the file comes from.
    IMPORT_PICK_HINT => "import-pick-hint",
    /// Backup and import: sending and reading the file.
    IMPORT_UPLOADING => "import-uploading",
    /// Backup and import: which step. $step (number).
    IMPORT_STEP => "import-step",
    /// Backup and import: when and by what the file was made. $when (text); $app (text): its version.
    IMPORT_MADE => "import-made",
    /// Backup and import: what the file holds. $records, $issue-count, $files, $people (numbers).
    IMPORT_HOLDS => "import-holds",
    /// Backup and import: photos and documents whose files aren't in it. $count (number).
    IMPORT_LEFT_OUT => "import-left-out",
    /// Backup and import: the vehicle is already here.
    IMPORT_ALREADY_HERE => "import-already-here",
    /// Backup and import: import as a copy.
    IMPORT_AS_COPY => "import-as-copy",
    /// Backup and import: what a copy is.
    IMPORT_AS_COPY_NOTE => "import-as-copy-note",
    /// Backup and import: the copy's name field.
    IMPORT_COPY_NAME_LABEL => "import-copy-name-label",
    /// Backup and import: a copy's suggested name. $name (text): the vehicle's.
    IMPORT_COPY_NAME => "import-copy-name",
    /// Backup and import: the next step.
    IMPORT_NEXT => "import-next",
    /// Backup and import: the step before.
    IMPORT_BACK => "import-back",
    /// Backup and import: step 2's heading.
    IMPORT_PEOPLE_HEADING => "import-people-heading",
    /// Backup and import: what step 2 is for.
    IMPORT_PEOPLE_INTRO => "import-people-intro",
    /// Backup and import: make a new account for a person.
    IMPORT_PERSON_NEW => "import-person-new",
    /// Backup and import: link a person to an account. $name (text); $username (text).
    IMPORT_PERSON_LINK => "import-person-link",
    /// Backup and import: what a new account is.
    IMPORT_PERSON_NEW_NOTE => "import-person-new-note",
    /// Backup and import: two people linked to one account, or the people don't fit.
    IMPORT_PEOPLE_PROBLEM => "import-people-problem",
    /// Backup and import: step 3's heading.
    IMPORT_GROUP_HEADING => "import-group-heading",
    /// Backup and import: the group field.
    IMPORT_GROUP => "import-group",
    /// Backup and import: the import is all or nothing.
    IMPORT_ALL_AT_ONCE => "import-all-at-once",
    /// Backup and import: the import button.
    IMPORT_ACTION => "import-action",
    /// Backup and import: while importing.
    IMPORT_IMPORTING => "import-importing",
    /// Backup and import: imported.
    IMPORT_DONE => "import-done",
    /// Backup and import: the new accounts. $names (text): their usernames.
    IMPORT_PEOPLE_MADE => "import-people-made",
    /// Backup and import: import another file.
    IMPORT_ANOTHER => "import-another",
    /// Backup and import: open the imported vehicle.
    IMPORT_OPEN => "import-open",
    /// Backup and import: not a file this app makes.
    IMPORT_NOT_AN_ARCHIVE => "import-not-an-archive",
    /// Backup and import: made by a newer app.
    IMPORT_NEWER_VERSION => "import-newer-version",
    /// Backup and import: the file was changed or damaged.
    IMPORT_DAMAGED => "import-damaged",
    /// Backup and import: the file holds what an archive never does.
    IMPORT_UNSAFE => "import-unsafe",
    /// Backup and import: the file is too big.
    IMPORT_TOO_LARGE => "import-too-large",
    /// Backup and import: a backup, not a vehicle file.
    IMPORT_NOT_A_VEHICLE => "import-not-a-vehicle",
    /// Backup and import: this file was imported before.
    IMPORT_ALREADY_IMPORTED => "import-already-imported",
    /// Backup and import: the upload is gone.
    IMPORT_UPLOAD_GONE => "import-upload-gone",
    /// Backup and import: the group is gone.
    IMPORT_NO_SUCH_GROUP => "import-no-such-group",
    /// Backup and import: only the household's Admin.
    IMPORT_NOT_ALLOWED => "import-not-allowed",
    /// Backup and import: the server couldn't do it.
    IMPORT_UNAVAILABLE => "import-unavailable",
    /// Backup and import: a vehicle file was chosen to restore.
    IMPORT_NOT_A_BACKUP => "import-not-a-backup",
    /// Backup and import: backing up the household.
    BACKUP_HEADING => "backup-heading",
    /// Backup and import: what a backup holds.
    BACKUP_INTRO => "backup-intro",
    /// Backup and import: include photos' originals.
    BACKUP_ORIGINALS => "backup-originals",
    /// Backup and import: make a backup.
    BACKUP_MAKE => "backup-make",
    /// Backup and import: a backup is being made.
    BACKUP_MAKING => "backup-making",
    /// Backup and import: when the last backup was made.
    BACKUP_LAST => "backup-last",
    /// Backup and import: no backup yet.
    BACKUP_NEVER => "backup-never",
    /// Backup and import: when a backup was last downloaded.
    BACKUP_LAST_DOWNLOADED => "backup-last-downloaded",
    /// Backup and import: a backup is ready to download.
    BACKUP_READY => "backup-ready",
    /// Backup and import: download the backup.
    BACKUP_DOWNLOAD => "backup-download",
    /// Backup and import: the backup is downloading.
    BACKUP_DOWNLOADING => "backup-downloading",
    /// Backup and import: the backup was downloaded.
    BACKUP_DOWNLOADED => "backup-downloaded",
    /// Backup and import: how many backups the server keeps.
    BACKUP_KEPT => "backup-kept",
    /// Backup and import: making the backup failed.
    BACKUP_FAILED => "backup-failed",
    /// Backup and import: backing up needs Admin mode.
    BACKUP_NOT_ALLOWED => "backup-not-allowed",
    /// Backup and import: restoring a backup.
    RESTORE_HEADING => "restore-heading",
    /// Backup and import: what restoring does.
    RESTORE_INTRO => "restore-intro",
    /// Backup and import: choose a backup.
    RESTORE_PICK => "restore-pick",
    /// Backup and import: what a backup file is.
    RESTORE_PICK_HINT => "restore-pick-hint",
    /// Backup and import: the backup is being sent.
    RESTORE_UPLOADING => "restore-uploading",
    /// Backup and import: which restore step.
    RESTORE_STEP => "restore-step",
    /// Backup and import: what the backup holds.
    RESTORE_HOLDS => "restore-holds",
    /// Backup and import: what's here now.
    RESTORE_HERE => "restore-here",
    /// Backup and import: what restoring would lose.
    RESTORE_LOSES => "restore-loses",
    /// Backup and import: accounts restoring would remove.
    RESTORE_LOSES_PEOPLE => "restore-loses-people",
    /// Backup and import: restoring loses nothing.
    RESTORE_LOSES_NOTHING => "restore-loses-nothing",
    /// Backup and import: the backup of now (step 2).
    RESTORE_NOW_HEADING => "restore-now-heading",
    /// Backup and import: why the backup of now is made.
    RESTORE_NOW_INTRO => "restore-now-intro",
    /// Backup and import: Next waits for the download.
    RESTORE_NOW_WAIT => "restore-now-wait",
    /// Backup and import: the first typed sentence's step.
    RESTORE_GATE_ONE => "restore-gate-one",
    /// Backup and import: the second typed sentence's step.
    RESTORE_GATE_TWO => "restore-gate-two",
    /// Backup and import: replace everything.
    RESTORE_REPLACE => "restore-replace",
    /// Backup and import: restoring.
    RESTORE_RUNNING => "restore-running",
    /// Backup and import: restored.
    RESTORE_DONE => "restore-done",
    /// Backup and import: the temporary passwords.
    RESTORE_PASSWORDS => "restore-passwords",
    /// Backup and import: sign in again after restoring.
    RESTORE_SIGN_IN => "restore-sign-in",
    /// Backup and import: the backup of now wasn't downloaded.
    RESTORE_NOT_DOWNLOADED => "restore-not-downloaded",
    /// Backup and import: a sentence was mistyped.
    RESTORE_MISTYPED => "restore-mistyped",
    /// Setup: the server was set up already.
    RESTORE_NOT_FRESH => "restore-not-fresh",
    /// Backup and import: restoring failed.
    RESTORE_FAILED => "restore-failed",
    /// Backup and import: restoring needs Admin mode.
    RESTORE_NOT_ALLOWED => "restore-not-allowed",
    /// Setup: restore from a backup instead.
    SETUP_RESTORE_LINK => "setup-restore-link",
    /// Setup: restoring from a backup.
    SETUP_RESTORE_TITLE => "setup-restore-title",
    /// Setup: what restoring while setting up does.
    SETUP_RESTORE_INTRO => "setup-restore-intro",
    /// Setup: restore.
    SETUP_RESTORE_ACTION => "setup-restore-action",
    /// Help: the formulas topic's name in the list of topics.
    HELP_TOPIC_FORMULAS => "help-topic-formulas",
    /// Help: the fuel economy topic's name.
    HELP_TOPIC_FUEL_ECONOMY => "help-topic-fuel-economy",
    /// Help: the due soon and warnings topic's name.
    HELP_TOPIC_DUE_SOON => "help-topic-due-soon",
    /// Help: the roles and modes topic's name.
    HELP_TOPIC_ROLES_AND_MODES => "help-topic-roles-and-modes",
    /// Help: the importing and backups topic's name.
    HELP_TOPIC_IMPORTING_AND_BACKUPS => "help-topic-importing-and-backups",
    /// ⓘ on the Fuel tab's Economy by stretch.
    INFO_FUEL_TAB => "info-fuel-tab",
    /// ⓘ on Due & squawks.
    INFO_DUE => "info-due",
    /// ⓘ on a requirement's rules.
    INFO_SCHEDULE_RULES => "info-schedule-rules",
    /// ⓘ beside the mode menu.
    INFO_MODES => "info-modes",
    /// ⓘ on the Roles screen.
    INFO_ROLES => "info-roles",
    /// ⓘ on a person's roles, in Users.
    INFO_PERSON_ROLES => "info-person-roles",
    /// ⓘ on Back up the household.
    INFO_BACKUP => "info-backup",
    /// ⓘ on Restore a backup.
    INFO_RESTORE => "info-restore",
    /// ⓘ on Import a vehicle.
    INFO_IMPORT_VEHICLE => "info-import-vehicle",
    /// ⓘ on Import fuel-ups' first step.
    INFO_FUEL_IMPORT => "info-fuel-import",
    /// ⓘ on Export backup….
    INFO_EXPORT_BACKUP => "info-export-backup",
    /// Help: the list of topics' name, for screen readers.
    HELP_TOPICS => "help-topics",
    /// Help, on a narrow window: back from a page to the list of topics.
    HELP_BACK => "help-back",
    /// An ⓘ's popover: opens its topic's page over the screen.
    HELP_MORE => "help-more",
    /// The help panel over the screen: its close button's name.
    HELP_PANEL_CLOSE => "help-panel-close",
}
