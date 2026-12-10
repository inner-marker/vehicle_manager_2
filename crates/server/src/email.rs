//! The server's optional email (phaseplan-6.md 4h; sub-plan 03; decision #091).
//!
//! **Set only in `.env`**, read at startup ([`from_environment`]):
//!
//! | Setting | |
//! |---|---|
//! | `VEHICLEMANAGER_SMTP_HOST` | the mail server; **empty means email is off** |
//! | `VEHICLEMANAGER_SMTP_PORT` | empty: 587 for STARTTLS, 465 for TLS |
//! | `VEHICLEMANAGER_SMTP_SECURITY` | `starttls` (the default) or `tls` |
//! | `VEHICLEMANAGER_SMTP_USERNAME` | to sign in to the mail server; empty for none |
//! | `VEHICLEMANAGER_SMTP_PASSWORD_FILE` | a file holding its password (a Docker secret) |
//! | `VEHICLEMANAGER_SMTP_FROM` | who emails come from, e.g. `Vehicle Manager <cars@example.com>` |
//! | `VEHICLEMANAGER_BASE_URL` | where links point, e.g. `https://nas.example.ts.net` |
//!
//! The password is read from its file, never from the environment, and is never shown or
//! logged. Without a base URL, emails with links (a password reset) aren't sent; the test
//! email still works. A wrong setting turns email off and says why in the log
//! ([`EmailSetup::Broken`]).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use domain::email::{EmailSetup, SmtpSecurity};
use domain::log_area;
use domain::secret::Secret;
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// The settings' environment variables, without the app prefix.
pub const HOST_ENV_NAME: &str = "SMTP_HOST";
/// The port.
pub const PORT_ENV_NAME: &str = "SMTP_PORT";
/// `starttls` or `tls`.
pub const SECURITY_ENV_NAME: &str = "SMTP_SECURITY";
/// The mail server's username.
pub const USERNAME_ENV_NAME: &str = "SMTP_USERNAME";
/// The file holding its password.
pub const PASSWORD_FILE_ENV_NAME: &str = "SMTP_PASSWORD_FILE";
/// The sender.
pub const FROM_ENV_NAME: &str = "SMTP_FROM";
/// Where links point.
pub const BASE_URL_ENV_NAME: &str = "BASE_URL";

/// How long the server waits for the mail server.
const SEND_TIMEOUT: Duration = Duration::from_secs(20);

/// The settings, read and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailSettings {
    /// The mail server.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// How it's reached.
    pub security: SmtpSecurity,
    /// The username and password to sign in to it, if any.
    pub credentials: Option<(String, Secret)>,
    /// The sender, as typed.
    pub from: String,
    /// Where links point, without a trailing `/`.
    pub base_url: Option<String>,
}

/// A setting that's wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    /// The port isn't a number from 1 to 65535.
    Port,
    /// The security isn't `starttls` or `tls`.
    Security,
    /// No sender, or not an address.
    From,
    /// A username without a password file, or the other way round.
    CredentialsHalfSet,
    /// The password file couldn't be read (or is empty).
    PasswordFile(String),
    /// The base URL doesn't start with `https://` or `http://`.
    BaseUrl,
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = domain::identity::env_var_name;
        match self {
            Self::Port => write!(formatter, "{} isn't a port number", name(PORT_ENV_NAME)),
            Self::Security => write!(
                formatter,
                "{} isn't `starttls` or `tls`",
                name(SECURITY_ENV_NAME)
            ),
            Self::From => write!(
                formatter,
                "{} is missing or isn't an address (`Name <name@example.com>`)",
                name(FROM_ENV_NAME)
            ),
            Self::CredentialsHalfSet => write!(
                formatter,
                "{} and {} go together: set both, or neither",
                name(USERNAME_ENV_NAME),
                name(PASSWORD_FILE_ENV_NAME)
            ),
            Self::PasswordFile(why) => write!(
                formatter,
                "can't read the password from {}: {why}",
                name(PASSWORD_FILE_ENV_NAME)
            ),
            Self::BaseUrl => write!(
                formatter,
                "{} must start with https:// (or http://)",
                name(BASE_URL_ENV_NAME)
            ),
        }
    }
}

/// Reads the settings with `setting` (a variable's value by its name without the prefix;
/// empty counts as unset) and `read_file` (the password file). `Ok(None)`: email is off.
///
/// # Errors
///
/// [`SettingsError`]: the first setting that's wrong.
pub fn settings_from(
    setting: impl Fn(&str) -> Option<String>,
    read_file: impl Fn(&str) -> std::io::Result<String>,
) -> Result<Option<EmailSettings>, SettingsError> {
    let get = |name: &str| {
        setting(name)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let Some(host) = get(HOST_ENV_NAME) else {
        return Ok(None);
    };
    let security = SmtpSecurity::from_setting(&get(SECURITY_ENV_NAME).unwrap_or_default())
        .ok_or(SettingsError::Security)?;
    let port = match get(PORT_ENV_NAME) {
        None => security.default_port(),
        Some(port) => port
            .parse::<u16>()
            .ok()
            .filter(|port| *port > 0)
            .ok_or(SettingsError::Port)?,
    };
    let from = get(FROM_ENV_NAME).ok_or(SettingsError::From)?;
    from.parse::<Mailbox>().map_err(|_| SettingsError::From)?;
    let credentials = match (get(USERNAME_ENV_NAME), get(PASSWORD_FILE_ENV_NAME)) {
        (None, None) => None,
        (Some(username), Some(file)) => {
            let password = read_file(&file)
                .map_err(|error| SettingsError::PasswordFile(error.kind().to_string()))?;
            // A file usually ends with a line break; the password doesn't.
            let password = password.trim_end_matches(['\r', '\n']);
            if password.is_empty() {
                return Err(SettingsError::PasswordFile("it's empty".to_owned()));
            }
            Some((username, Secret::new(password)))
        }
        _ => return Err(SettingsError::CredentialsHalfSet),
    };
    let base_url = match get(BASE_URL_ENV_NAME) {
        None => None,
        Some(url) if url.starts_with("https://") || url.starts_with("http://") => {
            Some(url.trim_end_matches('/').to_owned())
        }
        Some(_) => return Err(SettingsError::BaseUrl),
    };
    Ok(Some(EmailSettings {
        host,
        port,
        security,
        credentials,
        from,
        base_url,
    }))
}

/// One email, as sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentEmail {
    /// To.
    pub to: String,
    /// The subject.
    pub subject: String,
    /// The text.
    pub body: String,
}

/// Where emails go: a mail server, or (tests) a list.
#[derive(Clone)]
enum Transport {
    Smtp(AsyncSmtpTransport<Tokio1Executor>),
    Memory(Arc<Mutex<Vec<SentEmail>>>),
}

/// The server's email: off, set up wrongly, or ready to send.
#[derive(Clone)]
pub struct Email {
    setup: EmailSetup,
    from: Option<Mailbox>,
    transport: Option<Transport>,
}

impl std::fmt::Debug for Email {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Email")
            .field("setup", &self.setup)
            .finish_non_exhaustive()
    }
}

/// Why an email wasn't sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// Email is off or set up wrongly.
    Off,
    /// The address or the message couldn't be made.
    Address,
    /// The mail server refused it or couldn't be reached.
    Failed(String),
}

impl Email {
    /// Email off.
    #[must_use]
    pub const fn off() -> Self {
        Self {
            setup: EmailSetup::Off,
            from: None,
            transport: None,
        }
    }

    /// Email set up wrongly: none is sent.
    #[must_use]
    pub const fn broken() -> Self {
        Self {
            setup: EmailSetup::Broken,
            from: None,
            transport: None,
        }
    }

    /// Email through the mail server in `settings`. Nothing connects until an email is sent.
    ///
    /// # Errors
    ///
    /// The mail server's name can't be used for TLS.
    pub fn smtp(settings: &EmailSettings) -> Result<Self, String> {
        let builder = match settings.security {
            SmtpSecurity::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host)
            }
            SmtpSecurity::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host),
        }
        .map_err(|error| error.to_string())?;
        let mut builder = builder.port(settings.port).timeout(Some(SEND_TIMEOUT));
        if let Some((username, password)) = &settings.credentials {
            builder = builder.credentials(Credentials::new(
                username.clone(),
                password.expose().to_owned(),
            ));
        }
        Ok(Self::with_transport(
            settings,
            Transport::Smtp(builder.build()),
        ))
    }

    /// Email kept in `sent` instead of sent (tests), as if set up with `settings`.
    #[must_use]
    pub fn memory(settings: &EmailSettings, sent: Arc<Mutex<Vec<SentEmail>>>) -> Self {
        Self::with_transport(settings, Transport::Memory(sent))
    }

    fn with_transport(settings: &EmailSettings, transport: Transport) -> Self {
        Self {
            setup: EmailSetup::On {
                host: settings.host.clone(),
                port: settings.port,
                security: settings.security,
                from: settings.from.clone(),
                base_url: settings.base_url.clone(),
            },
            from: settings.from.parse().ok(),
            transport: Some(transport),
        }
    }

    /// How it's set up, for the Admin.
    #[must_use]
    pub const fn setup(&self) -> &EmailSetup {
        &self.setup
    }

    /// Where links point, if emails with links can be sent.
    #[must_use]
    pub fn base_url(&self) -> Option<&str> {
        match &self.setup {
            EmailSetup::On {
                base_url: Some(url),
                ..
            } => Some(url),
            EmailSetup::On { .. } | EmailSetup::Off | EmailSetup::Broken => None,
        }
    }

    /// Sends a plain-text email.
    ///
    /// # Errors
    ///
    /// [`SendError`].
    pub async fn send(&self, to: &str, subject: &str, body: &str) -> Result<(), SendError> {
        let (Some(transport), Some(from)) = (&self.transport, &self.from) else {
            return Err(SendError::Off);
        };
        match transport {
            Transport::Memory(sent) => {
                to.parse::<Mailbox>().map_err(|_| SendError::Address)?;
                sent.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(SentEmail {
                        to: to.to_owned(),
                        subject: subject.to_owned(),
                        body: body.to_owned(),
                    });
                Ok(())
            }
            Transport::Smtp(smtp) => {
                let message = Message::builder()
                    .from(from.clone())
                    .to(to.parse().map_err(|_| SendError::Address)?)
                    .subject(subject)
                    .header(ContentType::TEXT_PLAIN)
                    .body(body.to_owned())
                    .map_err(|_| SendError::Address)?;
                smtp.send(message).await.map(|_| ()).map_err(|error| {
                    tracing::warn!(target: log_area::APP, %error, "email not sent");
                    SendError::Failed(error.to_string())
                })
            }
        }
    }
}

/// The server's email from its environment variables (and the password file), logging how
/// it's set up (never the password).
#[must_use]
pub fn from_environment() -> Email {
    let settings = settings_from(
        |name| std::env::var(domain::identity::env_var_name(name)).ok(),
        |path: &str| std::fs::read_to_string(path),
    );
    match settings.map(|settings| settings.map(|settings| (Email::smtp(&settings), settings))) {
        Ok(None) => {
            tracing::info!(target: log_area::APP, "email is off (no mail server set)");
            Email::off()
        }
        Ok(Some((Ok(email), settings))) => {
            log_setup(&settings);
            email
        }
        Ok(Some((Err(error), _))) => broken(&error),
        Err(error) => broken(&error),
    }
}

/// Says in the log how email is set up (never the password).
fn log_setup(settings: &EmailSettings) {
    tracing::info!(target: log_area::APP, host = settings.host, port = settings.port, security = settings.security.setting(), signs_in = settings.credentials.is_some(), links = settings.base_url.is_some(), "email is set up");
    if settings.base_url.is_none() {
        tracing::warn!(target: log_area::APP, setting = %domain::identity::env_var_name(BASE_URL_ENV_NAME), "no base URL: password reset emails are off");
    }
}

/// Email set up wrongly, saying why in the log.
fn broken(error: &dyn std::fmt::Display) -> Email {
    tracing::error!(target: log_area::APP, %error, "email is set up wrongly, so it's off");
    Email::broken()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn read(
        values: &[(&str, &str)],
        files: &[(&str, &str)],
    ) -> Result<Option<EmailSettings>, SettingsError> {
        let values: HashMap<String, String> = values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        let files: HashMap<String, String> = files
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        settings_from(
            |name| values.get(name).cloned(),
            |path| {
                files
                    .get(path)
                    .cloned()
                    .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
            },
        )
    }

    const GMAIL: &[(&str, &str)] = &[
        ("SMTP_HOST", "smtp.gmail.com"),
        ("SMTP_USERNAME", "cars@example.com"),
        ("SMTP_PASSWORD_FILE", "/run/secrets/smtp_password"),
        ("SMTP_FROM", "Vehicle Manager <cars@example.com>"),
        ("BASE_URL", "https://nas.example.ts.net/"),
    ];

    #[test]
    fn the_settings_names_match_the_deploy_files() {
        // crates/app/tests/deploy_config.rs checks compose.yaml and .env.example use these.
        let names: Vec<String> = [
            HOST_ENV_NAME,
            PORT_ENV_NAME,
            SECURITY_ENV_NAME,
            USERNAME_ENV_NAME,
            PASSWORD_FILE_ENV_NAME,
            FROM_ENV_NAME,
            BASE_URL_ENV_NAME,
        ]
        .into_iter()
        .map(domain::identity::env_var_name)
        .collect();
        assert_eq!(
            names,
            [
                "VEHICLEMANAGER_SMTP_HOST",
                "VEHICLEMANAGER_SMTP_PORT",
                "VEHICLEMANAGER_SMTP_SECURITY",
                "VEHICLEMANAGER_SMTP_USERNAME",
                "VEHICLEMANAGER_SMTP_PASSWORD_FILE",
                "VEHICLEMANAGER_SMTP_FROM",
                "VEHICLEMANAGER_BASE_URL",
            ]
        );
    }

    #[test]
    fn no_host_means_email_is_off() {
        assert_eq!(read(&[], &[]), Ok(None));
        assert_eq!(
            read(&[("SMTP_HOST", "  "), ("SMTP_PORT", "x")], &[]),
            Ok(None)
        );
    }

    #[test]
    fn the_password_comes_from_its_file() {
        let settings = read(
            GMAIL,
            &[("/run/secrets/smtp_password", "abcd efgh ijkl mnop\n")],
        )
        .unwrap()
        .unwrap();
        assert_eq!(settings.port, 587, "STARTTLS's port");
        assert_eq!(settings.security, SmtpSecurity::StartTls);
        let (username, password) = settings.credentials.unwrap();
        assert_eq!(username, "cars@example.com");
        assert_eq!(
            password.expose(),
            "abcd efgh ijkl mnop",
            "without the line break"
        );
        assert_eq!(
            settings.base_url.as_deref(),
            Some("https://nas.example.ts.net")
        );
        assert_eq!(
            read(GMAIL, &[]),
            Err(SettingsError::PasswordFile("entity not found".to_owned()))
        );
        assert_eq!(
            read(GMAIL, &[("/run/secrets/smtp_password", "\n")]),
            Err(SettingsError::PasswordFile("it's empty".to_owned()))
        );
    }

    #[test]
    fn wrong_settings_are_refused() {
        let with = |name: &str, value: &str| {
            let mut values: Vec<(&str, &str)> = GMAIL
                .iter()
                .copied()
                .filter(|(each, _)| *each != name)
                .collect();
            values.push((name, value));
            read(&values, &[("/run/secrets/smtp_password", "secret")])
        };
        assert_eq!(with("SMTP_PORT", "0"), Err(SettingsError::Port));
        assert_eq!(with("SMTP_PORT", "smtp"), Err(SettingsError::Port));
        assert_eq!(with("SMTP_SECURITY", "ssl"), Err(SettingsError::Security));
        assert_eq!(with("SMTP_FROM", ""), Err(SettingsError::From));
        assert_eq!(
            with("SMTP_FROM", "not an address"),
            Err(SettingsError::From)
        );
        assert_eq!(
            with("SMTP_USERNAME", ""),
            Err(SettingsError::CredentialsHalfSet)
        );
        assert_eq!(
            with("BASE_URL", "nas.example.ts.net"),
            Err(SettingsError::BaseUrl)
        );
        let tls = with("SMTP_SECURITY", "TLS").unwrap().unwrap();
        assert_eq!((tls.security, tls.port), (SmtpSecurity::Tls, 465));
        let no_links = with("BASE_URL", "").unwrap().unwrap();
        assert_eq!(no_links.base_url, None);
    }

    #[test]
    fn the_password_never_shows_in_debug_output() {
        let settings = read(GMAIL, &[("/run/secrets/smtp_password", "hunter2hunter2")])
            .unwrap()
            .unwrap();
        assert!(!format!("{settings:?}").contains("hunter2"));
        let email = Email::smtp(&settings).unwrap();
        assert!(!format!("{email:?}").contains("hunter2"));
    }

    #[tokio::test]
    async fn off_sends_nothing() {
        assert_eq!(
            Email::off().send("sam@example.com", "Hi", "Hello").await,
            Err(SendError::Off)
        );
        assert_eq!(*Email::off().setup(), EmailSetup::Off);
        assert_eq!(Email::broken().base_url(), None);
    }
}
