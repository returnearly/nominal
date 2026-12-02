use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::Value;
use tokio::io::{AsyncWriteExt, BufReader};

use super::database::DatabaseTransport;
use super::dialer::{BoxedStream, StreamDialer, TokioStreamDialer};
use super::payload::Payload;
use super::tls::TlsOptions;
use super::{DatabaseUrl, ProbeError, RedisProtocol, RespValue, SocketOutcome, elapsed_ms};
use crate::enums::IpFamily;

const INFO_KEYS: [&str; 10] = [
    "redis_version",
    "redis_mode",
    "os",
    "arch_bits",
    "tcp_port",
    "uptime_in_seconds",
    "connected_clients",
    "used_memory_human",
    "role",
    "cluster_enabled",
];

type Connection = BufReader<BoxedStream>;

/// Talks RESP directly over the shared dialer, so Redis checks can tunnel through proxies.
pub struct RespRedisTransport {
    dialer: Arc<dyn StreamDialer>,
}

impl RespRedisTransport {
    pub fn new(dialer: Arc<dyn StreamDialer>) -> Self {
        Self { dialer }
    }
}

impl Default for RespRedisTransport {
    fn default() -> Self {
        Self::new(Arc::new(TokioStreamDialer))
    }
}

#[async_trait]
impl DatabaseTransport for RespRedisTransport {
    async fn connect(
        &self,
        url: &DatabaseUrl,
        timeout: Duration,
        family: IpFamily,
        verify_tls: bool,
        command: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome {
        let started = Instant::now();
        let tls = url.uses_tls().then(|| TlsOptions::new(&url.host, verify_tls));

        let dialed = match self
            .dialer
            .connect(&url.host, url.port, timeout, family, proxy_url, tls.as_ref())
            .await
        {
            Ok(dialed) => dialed,
            Err(error) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.0, None),
        };

        let ip = dialed.peer_ip.map(|ip| ip.to_string());
        let mut connection = BufReader::new(dialed.stream);

        let inspected = tokio::time::timeout(timeout, async {
            authenticate(&mut connection, url).await?;
            inspect(&mut connection, command).await
        })
        .await
        .unwrap_or_else(|_| Err(ProbeError::new("Redis connection closed.")));

        match inspected {
            Ok(payload) => SocketOutcome::ok(elapsed_ms(started), ip, Some(payload.encode())),
            Err(error) => SocketOutcome::failed(Some(elapsed_ms(started)), error.0, ip),
        }
    }
}

async fn authenticate(connection: &mut Connection, url: &DatabaseUrl) -> Result<(), ProbeError> {
    if let Some(password) = &url.password {
        match &url.user {
            Some(user) => send(connection, &["AUTH", user, password]).await?,
            None => send(connection, &["AUTH", password]).await?,
        };
    }

    if let Some(database) = &url.database {
        send(connection, &["SELECT", database]).await?;
    }

    Ok(())
}

async fn inspect(connection: &mut Connection, command: Option<&str>) -> Result<Payload, ProbeError> {
    if let Some(command) = command {
        let tokens = RedisProtocol::tokenize(command);

        if tokens.is_empty() {
            return Err(ProbeError::new("Redis command cannot be empty."));
        }

        let result = send(connection, &tokens).await?;

        return Ok(Payload::object([("result", result.to_json().into())]));
    }

    let pong = send(connection, &["PING"]).await?;
    let info = send(connection, &["INFO", "server"]).await?;
    let info = RedisProtocol::parse_info(info.as_str().unwrap_or_default());
    let dbsize = send(connection, &["DBSIZE"]).await?;

    let is_pong = pong.as_str().is_some_and(|pong| pong.eq_ignore_ascii_case("PONG"));
    let mut entries = vec![("pong".to_string(), Payload::Value(Value::Bool(is_pong)))];

    for key in INFO_KEYS {
        if let Some((_, value)) = info.iter().find(|(name, _)| name == key) {
            entries.push((key.to_string(), Payload::Value(Value::String(value.clone()))));
        }
    }

    entries.push(("dbsize".to_string(), dbsize.to_json().into()));

    Ok(Payload::Object(entries))
}

async fn send<S: AsRef<str> + Sync>(connection: &mut Connection, arguments: &[S]) -> Result<RespValue, ProbeError> {
    connection
        .write_all(&RedisProtocol::encode(arguments))
        .await
        .map_err(|_| ProbeError::new("Failed to write Redis command."))?;
    connection
        .flush()
        .await
        .map_err(|_| ProbeError::new("Failed to write Redis command."))?;

    RedisProtocol::decode(connection).await
}
