//! Email (phaseplan-6.md 4h; sub-plan 03): a person's optional address, and how the server's email
//! is set up, as the app shows it.
//!
//! Email is **optional**: with none set up, the app works as before. The server's settings come
//! from `.env` only, the password from a file; the app sees only what [`EmailSetup`] says
//! (never the password).

use serde::{Deserialize, Serialize};

use crate::i18n::{MessageId, messages};

/// How long an emailed password reset link works, in minutes (sub-plan 03).
pub const RESET_LINK_MINUTES: i64 = 30;

/// How long an emailed "Create your password" link for a new person works, in minutes (#072).
pub const NEW_USER_LINK_MINUTES: i64 = 10;

/// The longest address (RFC 5321's limit on a path).
pub const EMAIL_MAX_CHARS: usize = 254;

/// A person's email address: checked loosely (one `@`, something on each side, a dot in the
/// domain, no spaces), kept as typed, and compared ignoring case ([`EmailAddress::key`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailAddress(String);

/// Why an email address was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EmailError {
    /// Not an address (`name@example.com`).
    NotAnAddress,
    /// Longer than [`EMAIL_MAX_CHARS`].
    TooLong,
    /// Someone else has it.
    Taken,
}

impl EmailError {
    /// The message explaining the problem.
    #[must_use]
    pub const fn message(self) -> MessageId {
        match self {
            Self::NotAnAddress => messages::EMAIL_NOT_AN_ADDRESS,
            Self::TooLong => messages::EMAIL_TOO_LONG,
            Self::Taken => messages::EMAIL_TAKEN,
        }
    }
}

impl EmailAddress {
    /// Checks a typed address (trimmed).
    ///
    /// # Errors
    ///
    /// [`EmailError::NotAnAddress`] or [`EmailError::TooLong`].
    pub fn parse(input: &str) -> Result<Self, EmailError> {
        let address = input.trim();
        if address.chars().count() > EMAIL_MAX_CHARS {
            return Err(EmailError::TooLong);
        }
        let Some((local, domain)) = address.split_once('@') else {
            return Err(EmailError::NotAnAddress);
        };
        let fine = |character: char| {
            !character.is_whitespace()
                && !character.is_control()
                && !"<>()[],;:\"\\@".contains(character)
        };
        let domain_fine = domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.contains("..");
        if local.is_empty() || !local.chars().all(fine) || !domain_fine || !domain.chars().all(fine)
        {
            return Err(EmailError::NotAnAddress);
        }
        Ok(Self(address.to_owned()))
    }

    /// The address as typed.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The address for comparing: lowercase, so `Sam@Example.com` and `sam@example.com` are
    /// one person's.
    #[must_use]
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

impl std::fmt::Display for EmailAddress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// How email reaches the mail server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SmtpSecurity {
    /// STARTTLS, usually on port 587.
    StartTls,
    /// TLS from the start, usually on port 465.
    Tls,
}

impl SmtpSecurity {
    /// The setting's value in `.env`: `starttls` or `tls`.
    #[must_use]
    pub const fn setting(self) -> &'static str {
        match self {
            Self::StartTls => "starttls",
            Self::Tls => "tls",
        }
    }

    /// Reads the setting (any case); empty means STARTTLS.
    #[must_use]
    pub fn from_setting(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "starttls" => Some(Self::StartTls),
            "tls" => Some(Self::Tls),
            _ => None,
        }
    }

    /// The usual port.
    #[must_use]
    pub const fn default_port(self) -> u16 {
        match self {
            Self::StartTls => 587,
            Self::Tls => 465,
        }
    }

    /// How the app names it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StartTls => "STARTTLS",
            Self::Tls => "TLS",
        }
    }
}

/// The server's email, as the Admin sees it (never the password).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum EmailSetup {
    /// No mail server set (`VEHICLEMANAGER_SMTP_HOST` empty): the app works without email.
    Off,
    /// Set up.
    On {
        /// The mail server.
        host: String,
        /// Its port.
        port: u16,
        /// How it's reached.
        security: SmtpSecurity,
        /// Who emails come from.
        from: String,
        /// Where links point (`VEHICLEMANAGER_BASE_URL`); without it, emails with links aren't
        /// sent.
        base_url: Option<String>,
    },
    /// Set, but wrongly (the server's log says what); no email is sent.
    Broken,
}

impl EmailSetup {
    /// Whether emails with links (a password reset) can be sent.
    #[must_use]
    pub const fn sends_links(&self) -> bool {
        matches!(
            self,
            Self::On {
                base_url: Some(_),
                ..
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_loosely_and_compared_ignoring_case() {
        let sam = EmailAddress::parse("  Sam.Smith+cars@Example.co.uk ").unwrap();
        assert_eq!(sam.as_str(), "Sam.Smith+cars@Example.co.uk");
        assert_eq!(sam.key(), "sam.smith+cars@example.co.uk");
        for wrong in [
            "",
            "sam",
            "sam@",
            "@example.com",
            "sam@example",
            "sam@.example.com",
            "sam@example.com.",
            "sam@example..com",
            "sam smith@example.com",
            "sam@exa@mple.com",
            "<sam@example.com>",
            "sam@example.com\nBcc: x@example.com",
        ] {
            assert_eq!(
                EmailAddress::parse(wrong),
                Err(EmailError::NotAnAddress),
                "{wrong:?}"
            );
        }
        let long = format!("{}@example.com", "a".repeat(250));
        assert_eq!(EmailAddress::parse(&long), Err(EmailError::TooLong));
    }

    #[test]
    fn the_security_setting() {
        assert_eq!(SmtpSecurity::from_setting(""), Some(SmtpSecurity::StartTls));
        assert_eq!(SmtpSecurity::from_setting("TLS"), Some(SmtpSecurity::Tls));
        assert_eq!(SmtpSecurity::from_setting("ssl"), None);
        assert_eq!(SmtpSecurity::Tls.default_port(), 465);
    }

    #[test]
    fn links_need_a_base_url() {
        let on = |base_url: Option<&str>| EmailSetup::On {
            host: "smtp.example.com".into(),
            port: 587,
            security: SmtpSecurity::StartTls,
            from: "Vehicle Manager <cars@example.com>".into(),
            base_url: base_url.map(Into::into),
        };
        assert!(on(Some("https://nas.example.ts.net")).sends_links());
        assert!(!on(None).sends_links());
        assert!(!EmailSetup::Off.sends_links());
        assert!(!EmailSetup::Broken.sends_links());
    }
}
