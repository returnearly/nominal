use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MonitorType {
    Http,
    #[serde(rename = "graphql")]
    GraphQl,
    Ping,
    Tcp,
    Dns,
    Tls,
    Heartbeat,
    Udp,
    #[serde(rename = "websocket")]
    WebSocket,
    Mysql,
    Redis,
    Postgres,
}

impl MonitorType {
    pub const ALL: [Self; 12] = [
        Self::Http,
        Self::GraphQl,
        Self::Ping,
        Self::Tcp,
        Self::Dns,
        Self::Tls,
        Self::Heartbeat,
        Self::Udp,
        Self::WebSocket,
        Self::Mysql,
        Self::Redis,
        Self::Postgres,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::GraphQl => "graphql",
            Self::Ping => "ping",
            Self::Tcp => "tcp",
            Self::Dns => "dns",
            Self::Tls => "tls",
            Self::Heartbeat => "heartbeat",
            Self::Udp => "udp",
            Self::WebSocket => "websocket",
            Self::Mysql => "mysql",
            Self::Redis => "redis",
            Self::Postgres => "postgres",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::GraphQl => "GraphQL",
            Self::Ping => "Ping",
            Self::Tcp => "TCP",
            Self::Dns => "DNS",
            Self::Tls => "TLS",
            Self::Heartbeat => "Heartbeat",
            Self::Udp => "UDP",
            Self::WebSocket => "WebSocket",
            Self::Mysql => "MySQL",
            Self::Redis => "Redis",
            Self::Postgres => "PostgreSQL",
        }
    }

    pub fn uses_http_request(self) -> bool {
        matches!(self, Self::Http | Self::GraphQl)
    }

    pub fn wraps_graphql_body(self) -> bool {
        self == Self::GraphQl
    }

    pub fn uses_request_body(self) -> bool {
        matches!(
            self,
            Self::Http
                | Self::GraphQl
                | Self::Tcp
                | Self::Tls
                | Self::Udp
                | Self::WebSocket
                | Self::Mysql
                | Self::Redis
                | Self::Postgres
        )
    }

    pub fn uses_verify_tls(self) -> bool {
        matches!(
            self,
            Self::Http | Self::GraphQl | Self::Tls | Self::WebSocket | Self::Mysql | Self::Redis | Self::Postgres
        )
    }

    pub fn uses_proxy(self) -> bool {
        matches!(
            self,
            Self::Http | Self::GraphQl | Self::Tcp | Self::Tls | Self::WebSocket | Self::Redis
        )
    }

    pub fn uses_database_url(self) -> bool {
        matches!(self, Self::Mysql | Self::Redis | Self::Postgres)
    }

    pub fn uses_request_headers(self) -> bool {
        matches!(self, Self::Http | Self::GraphQl | Self::WebSocket)
    }

    pub fn uses_dns_query(self) -> bool {
        self == Self::Dns
    }

    pub fn is_heartbeat(self) -> bool {
        self == Self::Heartbeat
    }

    pub fn uses_outbound_probe(self) -> bool {
        !self.is_heartbeat()
    }

    pub fn supports_domain_expiration(self) -> bool {
        !matches!(self, Self::Dns | Self::Heartbeat)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MonitorStatus {
    Pending,
    Up,
    Down,
    Paused,
    Maintenance,
}

impl MonitorStatus {
    pub const ALL: [Self; 5] = [Self::Pending, Self::Up, Self::Down, Self::Paused, Self::Maintenance];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Up => "up",
            Self::Down => "down",
            Self::Paused => "paused",
            Self::Maintenance => "maintenance",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Up => "success",
            Self::Down => "danger",
            Self::Pending => "gray",
            Self::Paused => "purple",
            Self::Maintenance => "warning",
        }
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Up => "Healthy",
            Self::Down => "Unhealthy",
            Self::Pending => "Pending",
            Self::Paused => "Paused",
            Self::Maintenance => "Maintenance",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "UPPERCASE")]
pub enum DnsQueryType {
    A,
    Aaaa,
    Cname,
    Mx,
    Ns,
    Ptr,
    Srv,
    Txt,
}

impl DnsQueryType {
    pub const ALL: [Self; 8] = [
        Self::A,
        Self::Aaaa,
        Self::Cname,
        Self::Mx,
        Self::Ns,
        Self::Ptr,
        Self::Srv,
        Self::Txt,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::Aaaa => "AAAA",
            Self::Cname => "CNAME",
            Self::Mx => "MX",
            Self::Ns => "NS",
            Self::Ptr => "PTR",
            Self::Srv => "SRV",
            Self::Txt => "TXT",
        }
    }

    pub fn wire_type(self) -> u16 {
        match self {
            Self::A => 1,
            Self::Ns => 2,
            Self::Cname => 5,
            Self::Ptr => 12,
            Self::Mx => 15,
            Self::Txt => 16,
            Self::Aaaa => 28,
            Self::Srv => 33,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
}

impl HttpMethod {
    pub const ALL: [Self; 6] = [Self::Get, Self::Post, Self::Put, Self::Patch, Self::Delete, Self::Head];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IpFamily {
    Ipv4,
    Ipv6,
    Any,
}

impl IpFamily {
    pub const ALL: [Self; 3] = [Self::Ipv4, Self::Ipv6, Self::Any];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ipv4 => "ipv4",
            Self::Ipv6 => "ipv6",
            Self::Any => "any",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum HeartbeatSignal {
    Start,
    Finish,
    Error,
}

impl HeartbeatSignal {
    pub const ALL: [Self; 3] = [Self::Start, Self::Finish, Self::Error];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Finish => "finish",
            Self::Error => "error",
        }
    }

    /// A missing or empty route segment means the job finished...
    pub fn from_route(signal: Option<&str>) -> Option<Self> {
        match signal.unwrap_or_default() {
            "" | "finish" => Some(Self::Finish),
            "start" => Some(Self::Start),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    pub fn succeeded(self) -> bool {
        self == Self::Finish
    }
}

/// How a TLS check starts its handshake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StartTls {
    Auto,
    None,
    Postgres,
    Smtp,
    Imap,
    Pop3,
}

impl StartTls {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::None,
        Self::Postgres,
        Self::Smtp,
        Self::Imap,
        Self::Pop3,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::None => "none",
            Self::Postgres => "postgres",
            Self::Smtp => "smtp",
            Self::Imap => "imap",
            Self::Pop3 => "pop3",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::None => "None (direct TLS)",
            Self::Postgres => "PostgreSQL",
            Self::Smtp => "SMTP",
            Self::Imap => "IMAP",
            Self::Pop3 => "POP3",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Self::Auto | Self::None => 443,
            Self::Postgres => 5432,
            Self::Smtp => 587,
            Self::Imap => 143,
            Self::Pop3 => 110,
        }
    }

    /// The negotiation to run on `port`. `Auto` picks it from well-known ports.
    pub fn for_port(self, port: u16) -> Self {
        match (self, port) {
            (Self::Auto, 5432) => Self::Postgres,
            (Self::Auto, 25 | 587) => Self::Smtp,
            (Self::Auto, 143) => Self::Imap,
            (Self::Auto, 110) => Self::Pop3,
            (Self::Auto, _) => Self::None,
            (chosen, _) => chosen,
        }
    }
}

/// How a UDP monitor's request body is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BodyEncoding {
    Text,
    Hex,
    Base64,
}

impl BodyEncoding {
    pub const ALL: [Self; 3] = [Self::Text, Self::Hex, Self::Base64];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Hex => "hex",
            Self::Base64 => "base64",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Hex => "Hex",
            Self::Base64 => "Base64",
        }
    }

    pub fn is_binary(self) -> bool {
        self != Self::Text
    }

    /// The bytes to send. Hex and base64 ignore whitespace, and hex accepts a `0x` prefix.
    pub fn decode(self, body: &str) -> Result<Vec<u8>, &'static str> {
        use base64::Engine;

        let compact = || body.split_whitespace().collect::<String>();

        match self {
            Self::Text => Ok(body.as_bytes().to_vec()),
            Self::Hex => {
                let compact = compact();
                let digits = compact
                    .strip_prefix("0x")
                    .or_else(|| compact.strip_prefix("0X"))
                    .unwrap_or(&compact);

                hex::decode(digits).map_err(|_| "The payload must be hex, with two digits per byte.")
            }
            Self::Base64 => base64::engine::general_purpose::STANDARD
                .decode(compact())
                .map_err(|_| "The payload must be valid base64."),
        }
    }
}
