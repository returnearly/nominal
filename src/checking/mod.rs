//! The probing engine: transports for every monitor type, the shared stream dialer, and protocol codecs.

mod cache;
mod database;
mod database_url;
pub(crate) mod dialer;
mod dns;
mod dns_message;
mod domain_expiration;
mod http;
mod outcome;
mod payload;
mod ping;
mod proxy_tunnel;
mod proxy_url;
mod redact;
mod redis;
mod redis_protocol;
mod socket;
mod socket_address;
mod starttls;
mod tls;

pub use http::MAX_BODY_BYTES;
pub(crate) use http::{http_client, read_body};
pub(crate) mod url_parts;
mod websocket;
mod whois;

use std::time::Instant;

use laravel::context::Context;
use laravel::time::Timestamp;

pub use database::{DatabaseTransport, SqlxMysqlTransport, SqlxPostgresTransport};
pub use database_url::DatabaseUrl;
pub use dialer::{AsyncStream, BoxedStream, DialedStream, StreamDialer, TokioStreamDialer, connect_tcp, resolve};
pub use dns::{DnsTransport, UdpDnsTransport};
pub use dns_message::{DnsMessage, DnsResponse};
pub use domain_expiration::{
    DomainExpirationReader, DomainHostname, JsonClient, RdapThenWhoisDomainExpirationReader, ReqwestJsonClient,
};
pub use outcome::{DnsOutcome, PingOutcome, ProbeResult, SocketOutcome};
pub use ping::{IcmpThenTcpPingTransport, PingTransport};
pub use proxy_tunnel::ProxyTunnel;
pub use proxy_url::{ProxyConfig, ProxyUrl};
pub use redact::redact_credentials;
pub(crate) use redact::redact_unparsed;
pub use redis::RespRedisTransport;
pub use redis_protocol::{RedisProtocol, RespValue};
pub use socket::{
    DialerCertificateReader, StreamTcpTransport, StreamTlsTransport, TcpTransport, TlsCertificateReader, TlsTransport,
    TokioUdpTransport, UdpTransport,
};
pub use socket_address::SocketAddress;
pub use tls::{TlsOptions, certificate_expiry, trust_ca_bundle};
pub use websocket::{StreamWebSocketTransport, WebSocketRequest, WebSocketTransport};
pub use whois::{TcpWhoisTransport, WhoisClient, WhoisTransport};

/// A probe failure carrying the human-readable message stored on the check result.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ProbeError(pub String);

impl ProbeError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl From<std::io::Error> for ProbeError {
    fn from(error: std::io::Error) -> Self {
        Self(io_message(&error))
    }
}

/// An I/O error's message without Rust's ` (os error N)` suffix, matching PHP's stream error strings.
pub(crate) fn io_message(error: &std::io::Error) -> String {
    strip_os_error(&error.to_string())
}

pub(crate) fn strip_os_error(message: &str) -> String {
    match message.rfind(" (os error ") {
        Some(index) if message.ends_with(')') => message[..index].to_string(),
        _ => message.to_string(),
    }
}

pub(crate) fn elapsed_ms(started: Instant) -> i64 {
    i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX)
}

/// The application clock when running inside the app (so tests can travel in time), else the system clock.
pub(crate) fn now() -> Timestamp {
    match Context::current() {
        Some(_) => laravel::now().timestamp(),
        None => Timestamp::now(),
    }
}
