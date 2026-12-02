use std::time::Duration;

use laravel::config::Section;
use laravel::mail::{Address, Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use serde_json::{Map, Value};

/// The application's `smtp` mailer, from the same variables Laravel's PHP `smtp` mailer reads.
#[derive(Debug, Clone, Section)]
pub struct SmtpMailer {
    #[env("MAIL_SCHEME")]
    pub scheme: Option<String>,
    #[env("MAIL_HOST", default = "127.0.0.1")]
    pub host: String,
    #[env("MAIL_PORT", default = 2525)]
    pub port: u16,
    #[env("MAIL_USERNAME")]
    pub username: Option<String>,
    #[env("MAIL_PASSWORD")]
    pub password: Option<String>,
    #[env("MAIL_EHLO_DOMAIN")]
    pub ehlo_domain: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpScheme {
    /// Plain SMTP, upgraded with `STARTTLS` when the server offers it and `auto_tls` is on.
    Smtp,
    /// SMTP inside TLS from the first byte, usually on port 465.
    Smtps,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub scheme: SmtpScheme,
    pub auto_tls: bool,
    pub ehlo_domain: Option<String>,
    pub timeout: Option<Duration>,
}

impl SmtpSettings {
    /// A notification channel's own SMTP server, or `None` to send through the default mailer.
    pub fn from_channel_config(config: &Map<String, Value>) -> Option<Self> {
        let host = config_string(config.get("host"))?;
        let port = config_string(config.get("port")).map_or(587, |port| php_int(&port));
        let encryption = config_string(config.get("encryption"));

        let scheme = match encryption.as_deref() {
            Some("ssl" | "smtps") => SmtpScheme::Smtps,
            Some("none" | "tls" | "starttls") => SmtpScheme::Smtp,
            _ if port == 465 => SmtpScheme::Smtps,
            _ => SmtpScheme::Smtp,
        };

        Some(Self {
            host,
            port,
            username: config_string(config.get("username")),
            password: config_string(config.get("password")),
            scheme,
            auto_tls: encryption.as_deref() != Some("none"),
            ehlo_domain: None,
            timeout: None,
        })
    }

    pub fn from_mailer(mailer: &SmtpMailer) -> Self {
        let scheme = match mailer.scheme.as_deref() {
            Some("smtps") => SmtpScheme::Smtps,
            Some(_) => SmtpScheme::Smtp,
            None if mailer.port == 465 => SmtpScheme::Smtps,
            None => SmtpScheme::Smtp,
        };

        Self {
            host: mailer.host.clone(),
            port: mailer.port,
            username: mailer.username.clone().filter(|username| !username.is_empty()),
            password: mailer.password.clone(),
            scheme,
            auto_tls: true,
            ehlo_domain: mailer.ehlo_domain.clone().or_else(app_host),
            timeout: None,
        }
    }

    fn transport(&self) -> laravel::Result<AsyncSmtpTransport<Tokio1Executor>> {
        let mut builder = match self.scheme {
            SmtpScheme::Smtps => AsyncSmtpTransport::<Tokio1Executor>::relay(&self.host)?,
            SmtpScheme::Smtp if self.auto_tls => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.host)
                .tls(Tls::Opportunistic(TlsParameters::new(self.host.clone())?)),
            SmtpScheme::Smtp => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.host),
        }
        .port(self.port)
        .timeout(self.timeout.or(Some(Duration::from_secs(30))));

        if let Some(username) = &self.username {
            builder = builder.credentials(Credentials::new(
                username.clone(),
                self.password.clone().unwrap_or_default(),
            ));
        }

        if let Some(domain) = &self.ehlo_domain {
            builder = builder.hello_name(ClientId::Domain(domain.clone()));
        }

        Ok(builder.build())
    }
}

/// Sends rendered email over SMTP with lettre, for the `smtp` mailer and for notification
/// channels that bring their own SMTP server.
#[derive(Debug, Clone)]
pub struct SmtpTransport {
    settings: SmtpSettings,
}

impl SmtpTransport {
    pub fn new(settings: SmtpSettings) -> Self {
        Self { settings }
    }

    pub async fn deliver(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(lettre_address)
            .collect::<laravel::Result<Vec<_>>>()?;
        let envelope = Envelope::new(Some(lettre_address(email.from())?), recipients)?;
        let message = email.to_mime().await?;

        let response = self.settings.transport()?.send_raw(&envelope, &message).await?;

        Ok(match response.message().next() {
            Some(line) => SentMessage::new(line.to_string()),
            None => SentMessage::default(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        self.deliver(email).await
    }
}

fn lettre_address(address: &Address) -> laravel::Result<lettre::Address> {
    Ok(address.clone().into_ascii().email().parse::<lettre::Address>()?)
}

fn app_host() -> Option<String> {
    let url = std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost".into());

    url::Url::parse(&url).ok()?.host_str().map(String::from)
}

/// A setting as PHP's `ChannelMailer::string` reads it: numbers as text, blank strings as unset.
fn config_string(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.trim().to_string()).filter(|text| !text.is_empty()),
        _ => None,
    }
}

/// PHP's `(int)` cast of a port: leading digits, or 0.
fn php_int(value: &str) -> u16 {
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();

    digits.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn settings(config: Value) -> Option<SmtpSettings> {
        SmtpSettings::from_channel_config(config.as_object().unwrap())
    }

    #[test]
    fn channel_without_host_uses_the_default_mailer() {
        assert_eq!(settings(json!({ "to": "ops@example.com" })), None);
        assert_eq!(settings(json!({ "host": "  " })), None);
    }

    #[test]
    fn channel_smtp_scheme_follows_encryption_then_port() {
        let smtp = settings(json!({ "host": "mail.example.com" })).unwrap();
        assert_eq!((smtp.port, smtp.scheme, smtp.auto_tls), (587, SmtpScheme::Smtp, true));

        let smtp = settings(json!({ "host": "mail.example.com", "port": 465 })).unwrap();
        assert_eq!(smtp.scheme, SmtpScheme::Smtps);

        let smtp = settings(json!({ "host": "mail.example.com", "port": "465", "encryption": "tls" })).unwrap();
        assert_eq!(smtp.scheme, SmtpScheme::Smtp);

        let smtp = settings(json!({ "host": "mail.example.com", "encryption": "ssl" })).unwrap();
        assert_eq!(smtp.scheme, SmtpScheme::Smtps);

        let smtp = settings(json!({ "host": "mail.example.com", "encryption": "none", "username": "u" })).unwrap();
        assert_eq!((smtp.scheme, smtp.auto_tls), (SmtpScheme::Smtp, false));
        assert_eq!(smtp.username.as_deref(), Some("u"));
    }
}
