use url::form_urlencoded;

use super::ProbeError;
use super::socket_address::port_number;
use super::url_parts::{has_scheme, is_ipv6, parse_url, raw_url_decode, unbracket};
use crate::enums::MonitorType;

/// A MySQL, Redis, or PostgreSQL connection URL from a database monitor's target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatabaseUrl {
    pub monitor_type: MonitorType,
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub password: Option<String>,
    pub database: Option<String>,
    /// Query string options in their original order.
    pub options: Vec<(String, String)>,
}

impl DatabaseUrl {
    pub fn parse(target: &str, monitor_type: MonitorType) -> Result<Self, ProbeError> {
        if !monitor_type.uses_database_url() {
            return Err(ProbeError::new(format!(
                "Monitor type [{}] does not use a database URL.",
                monitor_type.as_str()
            )));
        }

        let target = target.trim();

        if target.is_empty() || !has_scheme(target) {
            return Err(ProbeError::new(Self::example(monitor_type)));
        }

        let invalid = || ProbeError::new(format!("Invalid target [{}].", super::redact_unparsed(target)));
        let parts = parse_url(target).ok_or_else(invalid)?;
        let host = parts.host.clone().ok_or_else(invalid)?;
        let scheme = parts.scheme.clone().unwrap_or_default().to_lowercase();

        if !Self::schemes(monitor_type).contains(&scheme.as_str()) {
            return Err(ProbeError::new(Self::example(monitor_type)));
        }

        let port = match parts.port {
            Some(port) => port_number(&port.to_string())?,
            None => Self::default_port(monitor_type, Some(&scheme))?,
        };

        Ok(Self {
            monitor_type,
            host: unbracket(&host).to_string(),
            port,
            user: parts
                .user
                .as_deref()
                .map(raw_url_decode)
                .filter(|user| !user.is_empty()),
            password: parts
                .pass
                .as_deref()
                .map(raw_url_decode)
                .filter(|pass| !pass.is_empty()),
            database: database(parts.path.as_deref()),
            options: options(parts.query.as_deref()),
            scheme,
        })
    }

    pub fn option(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    pub fn uses_tls(&self) -> bool {
        if matches!(self.scheme.as_str(), "mysqls" | "mariadbs" | "rediss" | "postgresqls") {
            return true;
        }

        matches!(
            self.explicit_ssl_mode().as_str(),
            "require" | "required" | "verify-ca" | "verify-full"
        )
    }

    pub fn ssl_mode(&self, verify_tls: bool) -> String {
        let explicit = self.explicit_ssl_mode();

        if !explicit.is_empty() {
            return explicit;
        }

        if !self.uses_tls() {
            return "disable".into();
        }

        if verify_tls { "verify-full" } else { "require" }.into()
    }

    pub fn redacted(&self) -> String {
        let mut auth = String::new();

        if self.user.is_some() || self.password.is_some() {
            auth.push_str(self.user.as_deref().unwrap_or_default());

            if self.password.is_some() {
                auth.push_str(":***");
            }

            auth.push('@');
        }

        let host = if self.is_ipv6() {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let path = self.database.as_ref().map(|db| format!("/{db}")).unwrap_or_default();
        let query = if self.options.is_empty() {
            String::new()
        } else {
            let encoded = form_urlencoded::Serializer::new(String::new())
                .extend_pairs(&self.options)
                .finish();

            format!("?{encoded}")
        };

        format!("{}://{auth}{host}:{}{path}{query}", self.scheme, self.port)
    }

    pub fn is_ipv6(&self) -> bool {
        is_ipv6(&self.host)
    }

    pub fn schemes(monitor_type: MonitorType) -> &'static [&'static str] {
        match monitor_type {
            MonitorType::Mysql => &["mysql", "mysqls", "mariadb", "mariadbs"],
            MonitorType::Redis => &["redis", "rediss"],
            MonitorType::Postgres => &["postgres", "postgresql", "pgsql", "postgresqls"],
            _ => &[],
        }
    }

    pub fn default_port(monitor_type: MonitorType, scheme: Option<&str>) -> Result<u16, ProbeError> {
        match monitor_type {
            MonitorType::Mysql => Ok(3306),
            MonitorType::Redis if scheme == Some("rediss") => Ok(6380),
            MonitorType::Redis => Ok(6379),
            MonitorType::Postgres => Ok(5432),
            other => Err(ProbeError::new(format!(
                "Monitor type [{}] does not use a database URL.",
                other.as_str()
            ))),
        }
    }

    pub fn example(monitor_type: MonitorType) -> &'static str {
        match monitor_type {
            MonitorType::Mysql => "MySQL targets must be a URL such as mysql://user:pass@db.example.com:3306/app.",
            MonitorType::Redis => "Redis targets must be a URL such as redis://:pass@cache.example.com:6379/0.",
            MonitorType::Postgres => {
                "PostgreSQL targets must be a URL such as postgres://user:pass@db.example.com:5432/app."
            }
            _ => "Target must be a database connection URL.",
        }
    }

    fn explicit_ssl_mode(&self) -> String {
        self.option("sslmode")
            .or_else(|| self.option("ssl-mode"))
            .unwrap_or_default()
            .to_lowercase()
    }
}

fn database(path: Option<&str>) -> Option<String> {
    let path = path.filter(|path| !path.is_empty() && *path != "/")?;
    let database = raw_url_decode(path.trim_start_matches('/'));

    (!database.is_empty()).then_some(database)
}

/// PHP's `parse_str()`, keeping only scalar values and the last value for repeated keys.
fn options(query: Option<&str>) -> Vec<(String, String)> {
    let mut options: Vec<(String, String)> = Vec::new();

    for (key, value) in form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
        if key.is_empty() || key.contains('[') {
            continue;
        }

        let key = key.replace(['.', ' '], "_");

        match options.iter_mut().find(|(name, _)| *name == key) {
            Some(existing) => existing.1 = value.into_owned(),
            None => options.push((key, value.into_owned())),
        }
    }

    options
}
