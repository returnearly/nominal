use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::ProbeError;
use super::url_parts::{is_ipv6, parse_url, raw_url_decode, unbracket};

/// An outbound HTTP(S) or SOCKS proxy, from a monitor's `proxy_url` or the `NOMINAL_PROXY_URL` family of env vars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyUrl {
    /// One of `http`, `https`, `socks4`, `socks4a`, `socks5`, or `socks5h`.
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

/// The process-wide proxy settings used by HTTP checks when a monitor has no proxy of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProxyConfig {
    pub url: Option<String>,
    pub http: Option<String>,
    pub https: Option<String>,
    pub all: Option<String>,
    pub no: Vec<String>,
}

impl ProxyUrl {
    pub fn parse(url: &str) -> Result<Self, ProbeError> {
        let url = url.trim();

        if url.is_empty() {
            return Err(ProbeError::new("Proxy URL cannot be empty."));
        }

        let invalid = || ProbeError::new(format!("Invalid proxy URL [{url}]."));
        let parts = parse_url(url).ok_or_else(invalid)?;
        let host = parts.host.ok_or_else(invalid)?;
        let scheme = parts.scheme.unwrap_or_default().to_lowercase();

        let scheme = match scheme.as_str() {
            "http" | "https" | "socks4" | "socks4a" | "socks5" | "socks5h" => scheme,
            "socks" => "socks5".to_string(),
            _ => {
                return Err(ProbeError::new(format!(
                    "Unsupported proxy scheme [{scheme}]. Use http, https, socks4, socks5, or socks5h."
                )));
            }
        };

        let port = parts.port.unwrap_or_else(|| u32::from(default_port(&scheme)));
        let port = u16::try_from(port)
            .ok()
            .filter(|port| *port >= 1)
            .ok_or_else(|| ProbeError::new(format!("Invalid proxy port [{port}].")))?;

        Ok(Self {
            host: unbracket(&host).to_string(),
            port,
            username: parts.user.as_deref().map(raw_url_decode),
            password: parts.pass.as_deref().map(raw_url_decode),
            scheme,
        })
    }

    pub fn try_parse(url: Option<&str>) -> Result<Option<Self>, ProbeError> {
        match url.filter(|url| !url.trim().is_empty()) {
            Some(url) => Self::parse(url).map(Some),
            None => Ok(None),
        }
    }

    pub fn is_socks(&self) -> bool {
        self.scheme.starts_with("socks")
    }

    pub fn is_http(&self) -> bool {
        self.scheme == "http" || self.scheme == "https"
    }

    pub fn remote_dns(&self) -> bool {
        self.scheme == "socks5h" || self.scheme == "socks4a"
    }

    pub fn host_with_port(&self) -> String {
        if is_ipv6(&self.host) {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn basic_authorization(&self) -> Option<String> {
        let username = self.username.as_ref()?;
        let credentials = format!("{username}:{}", self.password.as_deref().unwrap_or_default());

        Some(format!("Basic {}", STANDARD.encode(credentials)))
    }
}

fn default_port(scheme: &str) -> u16 {
    match scheme {
        "http" => 80,
        "https" => 443,
        _ => 1080,
    }
}

impl ProxyConfig {
    /// Read the same variables as PHP's `config('nominal.proxy')`.
    pub fn from_env() -> Self {
        let env = |names: &[&str]| {
            names
                .iter()
                .find_map(|name| std::env::var(name).ok().filter(|value| !value.trim().is_empty()))
                .map(|value| value.trim().to_string())
        };

        Self {
            url: env(&["NOMINAL_PROXY_URL"]),
            http: env(&["HTTP_PROXY", "http_proxy"]),
            https: env(&["HTTPS_PROXY", "https_proxy"]),
            all: env(&["ALL_PROXY", "all_proxy", "SOCKS_PROXY", "socks_proxy"]),
            no: env(&["NO_PROXY", "no_proxy"])
                .map(|hosts| {
                    hosts
                        .split(',')
                        .map(str::trim)
                        .filter(|host| !host.is_empty())
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// The proxies for `http://` and `https://` requests respectively, mirroring `ProxyUrl::guzzleFromConfig()`.
    pub fn resolved(&self) -> (Option<String>, Option<String>) {
        if let Some(url) = &self.url {
            return (Some(url.clone()), Some(url.clone()));
        }

        let http = self.http.clone().or_else(|| self.all.clone());
        let https = self
            .https
            .clone()
            .or_else(|| self.http.clone())
            .or_else(|| self.all.clone());

        (http, https)
    }
}
