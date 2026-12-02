use super::ProbeError;
use super::url_parts::{has_scheme, is_ipv6, parse_url, unbracket};

/// A host and port parsed from a monitor target such as `db.example.com:5432`, `[::1]:53`, or `wss://host/path`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SocketAddress {
    pub host: String,
    pub port: u16,
    pub scheme: Option<String>,
    pub path: String,
}

impl SocketAddress {
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
            scheme: None,
            path: String::new(),
        }
    }

    pub fn parse(target: &str, default_port: Option<u16>) -> Result<Self, ProbeError> {
        let target = target.trim();

        if target.is_empty() {
            return Err(ProbeError::new("Target cannot be empty."));
        }

        if has_scheme(target) {
            return Self::from_url(target, default_port);
        }

        if target.starts_with('[') {
            return Self::from_bracketed(target, default_port);
        }

        if target.matches(':').count() > 1 {
            return Err(ProbeError::new(
                "IPv6 targets must be wrapped in brackets, e.g. [2001:db8::1]:5432.",
            ));
        }

        if let Some((host, port)) = target.split_once(':') {
            if host.is_empty() {
                return Err(ProbeError::new("Target host cannot be empty."));
            }

            return Ok(Self::new(host, port_number(port)?));
        }

        Ok(Self::new(target, require_default_port(default_port)?))
    }

    pub fn host_with_port(&self) -> String {
        if self.is_ipv6() {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn is_ipv6(&self) -> bool {
        is_ipv6(&self.host)
    }

    fn from_url(target: &str, default_port: Option<u16>) -> Result<Self, ProbeError> {
        let invalid = || ProbeError::new(format!("Invalid target [{target}]."));
        let parts = parse_url(target).ok_or_else(invalid)?;
        let host = parts.host.ok_or_else(invalid)?;

        let port = match parts.port {
            Some(port) => port_number(&port.to_string())?,
            None => require_default_port(default_port)?,
        };

        let mut path = parts.path.unwrap_or_default();

        if let Some(query) = parts.query.filter(|query| !query.is_empty()) {
            path.push('?');
            path.push_str(&query);
        }

        Ok(Self {
            host: unbracket(&host).to_string(),
            port,
            scheme: parts.scheme.map(|scheme| scheme.to_lowercase()),
            path,
        })
    }

    fn from_bracketed(target: &str, default_port: Option<u16>) -> Result<Self, ProbeError> {
        let invalid = || ProbeError::new(format!("Invalid target [{target}]."));
        let end = target.find(']').ok_or_else(invalid)?;
        let host = &target[1..end];
        let rest = &target[end + 1..];

        if host.is_empty() {
            return Err(invalid());
        }

        let port = match rest.strip_prefix(':') {
            Some(port) if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) => port_number(port)?,
            Some(_) => return Err(invalid()),
            None if rest.is_empty() => require_default_port(default_port)?,
            None => return Err(invalid()),
        };

        Ok(Self::new(host, port))
    }
}

pub(crate) fn port_number(port: &str) -> Result<u16, ProbeError> {
    let invalid = || ProbeError::new(format!("Invalid port [{port}]."));

    if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid());
    }

    match port.parse::<u32>() {
        Ok(value @ 1..=65535) => Ok(value as u16),
        _ => Err(invalid()),
    }
}

fn require_default_port(default_port: Option<u16>) -> Result<u16, ProbeError> {
    let port = default_port.ok_or_else(|| ProbeError::new("Target must include a port, e.g. host:5432."))?;

    port_number(&port.to_string())
}
