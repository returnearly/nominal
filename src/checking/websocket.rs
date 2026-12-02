use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::error::ProtocolError;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

use super::dialer::{BoxedStream, StreamDialer, TokioStreamDialer};
use super::socket::lossy;
use super::tls::TlsOptions;
use super::url_parts::is_ipv6;
use super::{ProbeError, SocketOutcome, elapsed_ms};
use crate::enums::IpFamily;

/// Everything needed to open (and optionally exchange one message over) a WebSocket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSocketRequest {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub secure: bool,
    pub timeout: Duration,
    pub family: IpFamily,
    pub verify_tls: bool,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
    pub proxy_url: Option<String>,
}

#[async_trait]
pub trait WebSocketTransport: Send + Sync {
    async fn connect(&self, request: &WebSocketRequest) -> SocketOutcome;
}

/// Performs the WebSocket upgrade with tokio-tungstenite over a connection from the shared dialer.
pub struct StreamWebSocketTransport {
    dialer: Arc<dyn StreamDialer>,
}

impl StreamWebSocketTransport {
    pub fn new(dialer: Arc<dyn StreamDialer>) -> Self {
        Self { dialer }
    }
}

impl Default for StreamWebSocketTransport {
    fn default() -> Self {
        Self::new(Arc::new(TokioStreamDialer))
    }
}

#[async_trait]
impl WebSocketTransport for StreamWebSocketTransport {
    async fn connect(&self, request: &WebSocketRequest) -> SocketOutcome {
        let started = Instant::now();
        let tls = request
            .secure
            .then(|| TlsOptions::new(&request.host, request.verify_tls));

        let dialed = match self
            .dialer
            .connect(
                &request.host,
                request.port,
                request.timeout,
                request.family,
                request.proxy_url.as_deref(),
                tls.as_ref(),
            )
            .await
        {
            Ok(dialed) => dialed,
            Err(error) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.0, None),
        };

        let ip = dialed.peer_ip.map(|ip| ip.to_string());

        let mut socket = match tokio::time::timeout(request.timeout, upgrade(dialed.stream, request)).await {
            Ok(Ok(socket)) => socket,
            Ok(Err(error)) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.0, ip),
            Err(_) => return SocketOutcome::failed(Some(elapsed_ms(started)), "WebSocket upgrade failed.", ip),
        };

        let response = match request.body.as_deref().filter(|body| !body.is_empty()) {
            Some(body) => match socket.send(Message::text(body)).await {
                Ok(()) => tokio::time::timeout(request.timeout, read_text(&mut socket))
                    .await
                    .unwrap_or(None),
                Err(error) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.to_string(), ip),
            },
            None => None,
        };

        SocketOutcome::ok(elapsed_ms(started), ip, response)
    }
}

async fn upgrade(stream: BoxedStream, request: &WebSocketRequest) -> Result<WebSocketStream<BoxedStream>, ProbeError> {
    let scheme = if request.secure { "wss" } else { "ws" };
    let host = if is_ipv6(&request.host) {
        format!("[{}]", request.host)
    } else {
        request.host.clone()
    };
    let default_port = if request.secure { 443 } else { 80 };
    let authority = if request.port == default_port {
        host
    } else {
        format!("{host}:{}", request.port)
    };
    let path = match request.path.as_str() {
        "" => "/".to_string(),
        path if path.starts_with('/') => path.to_string(),
        path => format!("/{path}"),
    };

    let mut upgrade = format!("{scheme}://{authority}{path}")
        .into_client_request()
        .map_err(|error| ProbeError::new(error.to_string()))?;
    let headers = upgrade.headers_mut();
    headers.insert("Origin", HeaderValue::from_static("http://localhost"));

    for (name, value) in &request.headers {
        if let (Ok(name), Ok(value)) = (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(value)) {
            headers.insert(name, value);
        }
    }

    let (socket, _) = tokio_tungstenite::client_async(upgrade, stream)
        .await
        .map_err(|error| match error {
            WsError::Http(_) => ProbeError::new("WebSocket upgrade failed."),
            WsError::Protocol(ProtocolError::SecWebSocketAcceptKeyMismatch) => {
                ProbeError::new("WebSocket accept header mismatch.")
            }
            other => ProbeError::new(other.to_string()),
        })?;

    Ok(socket)
}

async fn read_text(socket: &mut WebSocketStream<BoxedStream>) -> Option<String> {
    loop {
        match socket.next().await? {
            Ok(Message::Text(text)) => return Some(text.to_string()),
            Ok(Message::Binary(bytes)) => return Some(lossy(&bytes)),
            Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_)) => continue,
            Ok(Message::Close(_)) | Err(_) => return None,
        }
    }
}
