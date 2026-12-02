use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use laravel::time::Timestamp;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UdpSocket;

use super::dialer::{BoxedStream, StreamDialer, TokioStreamDialer, resolve};
use super::tls::{TlsOptions, certificate_expiry};
use super::{ProbeError, SocketOutcome, elapsed_ms};
use crate::enums::IpFamily;

const RESPONSE_LIMIT: usize = 1024;

#[async_trait]
pub trait TcpTransport: Send + Sync {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        body: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome;
}

#[async_trait]
pub trait UdpTransport: Send + Sync {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        body: Option<&str>,
    ) -> SocketOutcome;
}

#[async_trait]
pub trait TlsTransport: Send + Sync {
    #[allow(clippy::too_many_arguments)]
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        verify_tls: bool,
        body: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome;
}

#[async_trait]
pub trait TlsCertificateReader: Send + Sync {
    async fn expires_at(&self, host: &str, port: u16, timeout: Duration, proxy_url: Option<&str>) -> Option<Timestamp>;
}

/// Connects over the shared dialer and optionally exchanges a payload.
pub struct StreamTcpTransport {
    dialer: Arc<dyn StreamDialer>,
}

impl StreamTcpTransport {
    pub fn new(dialer: Arc<dyn StreamDialer>) -> Self {
        Self { dialer }
    }
}

impl Default for StreamTcpTransport {
    fn default() -> Self {
        Self::new(Arc::new(TokioStreamDialer))
    }
}

#[async_trait]
impl TcpTransport for StreamTcpTransport {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        body: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome {
        let started = Instant::now();

        let mut dialed = match self.dialer.connect(host, port, timeout, family, proxy_url, None).await {
            Ok(dialed) => dialed,
            Err(error) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.0, None),
        };

        let latency_ms = elapsed_ms(started);
        let ip = dialed.peer_ip.map(|ip| ip.to_string());
        let response = exchange(&mut dialed.stream, body, timeout).await;

        SocketOutcome::ok(latency_ms, ip, response)
    }
}

/// Opens a TLS session over the shared dialer, capturing the certificate's expiry.
pub struct StreamTlsTransport {
    dialer: Arc<dyn StreamDialer>,
}

impl StreamTlsTransport {
    pub fn new(dialer: Arc<dyn StreamDialer>) -> Self {
        Self { dialer }
    }
}

impl Default for StreamTlsTransport {
    fn default() -> Self {
        Self::new(Arc::new(TokioStreamDialer))
    }
}

#[async_trait]
impl TlsTransport for StreamTlsTransport {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        verify_tls: bool,
        body: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome {
        let started = Instant::now();
        let tls = TlsOptions::new(host, verify_tls);

        let mut dialed = match self
            .dialer
            .connect(host, port, timeout, family, proxy_url, Some(&tls))
            .await
        {
            Ok(dialed) => dialed,
            Err(error) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.0, None),
        };

        let latency_ms = elapsed_ms(started);
        let ip = dialed.peer_ip.map(|ip| ip.to_string());
        let expires_at = certificate_expiry(&dialed.peer_certificates);
        let response = exchange(&mut dialed.stream, body, timeout).await;

        SocketOutcome::ok(latency_ms, ip, response).with_certificate_expiry(expires_at)
    }
}

/// Reads a server's certificate expiry without verifying the chain, for HTTP checks' `[CERTIFICATE_EXPIRATION]`.
pub struct DialerCertificateReader {
    dialer: Arc<dyn StreamDialer>,
}

impl DialerCertificateReader {
    pub fn new(dialer: Arc<dyn StreamDialer>) -> Self {
        Self { dialer }
    }
}

impl Default for DialerCertificateReader {
    fn default() -> Self {
        Self::new(Arc::new(TokioStreamDialer))
    }
}

#[async_trait]
impl TlsCertificateReader for DialerCertificateReader {
    async fn expires_at(&self, host: &str, port: u16, timeout: Duration, proxy_url: Option<&str>) -> Option<Timestamp> {
        let tls = TlsOptions::new(host, false);
        let dialed = self
            .dialer
            .connect(host, port, timeout, IpFamily::Any, proxy_url, Some(&tls))
            .await
            .ok()?;

        certificate_expiry(&dialed.peer_certificates)
    }
}

/// Sends datagrams from a socket bound in the requested family.
#[derive(Clone, Copy, Debug, Default)]
pub struct TokioUdpTransport;

#[async_trait]
impl UdpTransport for TokioUdpTransport {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        body: Option<&str>,
    ) -> SocketOutcome {
        let started = Instant::now();

        let socket = match connect_udp(host, port, family).await {
            Ok(socket) => socket,
            Err(error) => return SocketOutcome::failed(Some(elapsed_ms(started)), error.0, None),
        };

        let latency_ms = elapsed_ms(started);
        let ip = socket.peer_addr().ok().map(|address| address.ip().to_string());

        let Some(body) = body.filter(|body| !body.is_empty()) else {
            return SocketOutcome::ok(latency_ms, ip, None);
        };

        let _ = socket.send(body.as_bytes()).await;
        let mut buffer = vec![0u8; RESPONSE_LIMIT];

        match tokio::time::timeout(timeout, socket.recv(&mut buffer)).await {
            Ok(Ok(read)) => SocketOutcome::ok(latency_ms, ip, Some(lossy(&buffer[..read]))),
            _ => SocketOutcome::failed(Some(elapsed_ms(started)), "UDP response timed out", ip),
        }
    }
}

/// Bind a UDP socket in the family of the first matching address and connect it there.
pub(crate) async fn connect_udp(host: &str, port: u16, family: IpFamily) -> Result<UdpSocket, ProbeError> {
    let address = *resolve(host, port, family)
        .await?
        .first()
        .ok_or_else(|| ProbeError::new("UDP connection failed"))?;

    let local: SocketAddr = if address.is_ipv4() {
        "0.0.0.0:0".parse().expect("valid address")
    } else {
        "[::]:0".parse().expect("valid address")
    };

    let socket = UdpSocket::bind(local).await?;
    socket.connect(address).await?;

    Ok(socket)
}

/// Write the payload and read up to 1KiB back, like the PHP transports' `fwrite` then `fread($client, 1024)`.
async fn exchange(stream: &mut BoxedStream, body: Option<&str>, timeout: Duration) -> Option<String> {
    let body = body.filter(|body| !body.is_empty())?;
    let _ = stream.write_all(body.as_bytes()).await;
    let _ = stream.flush().await;
    let mut buffer = vec![0u8; RESPONSE_LIMIT];

    match tokio::time::timeout(timeout, stream.read(&mut buffer)).await {
        Ok(Ok(read)) => Some(lossy(&buffer[..read])),
        Ok(Err(_)) => None,
        Err(_) => Some(String::new()),
    }
}

pub(crate) fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
