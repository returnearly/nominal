use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use async_trait::async_trait;
use rustls::pki_types::CertificateDer;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;

use super::tls::{TlsOptions, handshake};
use super::url_parts::unbracket;
use super::{ProbeError, ProxyTunnel, ProxyUrl, io_message};
use crate::enums::IpFamily;

pub trait AsyncStream: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send + ?Sized> AsyncStream for T {}

pub type BoxedStream = Box<dyn AsyncStream>;

/// An open connection from a [`StreamDialer`].
pub struct DialedStream {
    pub stream: BoxedStream,
    /// The IP of the socket's peer, which is the proxy when tunneling (like PHP's `stream_socket_get_name`).
    pub peer_ip: Option<IpAddr>,
    /// The target's certificate chain when the connection was wrapped in TLS.
    pub peer_certificates: Vec<CertificateDer<'static>>,
}

/// Opens TCP (and optionally TLS) connections, tunneling through an HTTP or SOCKS proxy when given.
#[async_trait]
pub trait StreamDialer: Send + Sync {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        proxy_url: Option<&str>,
        tls: Option<&TlsOptions>,
    ) -> Result<DialedStream, ProbeError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TokioStreamDialer;

#[async_trait]
impl StreamDialer for TokioStreamDialer {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        proxy_url: Option<&str>,
        tls: Option<&TlsOptions>,
    ) -> Result<DialedStream, ProbeError> {
        let proxy = ProxyUrl::try_parse(proxy_url)?;

        tokio::time::timeout(timeout, dial(host, port, family, proxy, tls))
            .await
            .map_err(|_| ProbeError::new("Connection timed out"))?
    }
}

async fn dial(
    host: &str,
    port: u16,
    family: IpFamily,
    proxy: Option<ProxyUrl>,
    tls: Option<&TlsOptions>,
) -> Result<DialedStream, ProbeError> {
    let Some(proxy) = proxy else {
        let tcp = connect_tcp(host, port, family).await?;
        let peer_ip = tcp.peer_addr().ok().map(|address| address.ip());

        return secure(Box::new(tcp), peer_ip, tls).await;
    };

    let tcp = connect_tcp(&proxy.host, proxy.port, family)
        .await
        .map_err(|error| ProbeError::new(format!("Proxy connection failed: {error}")))?;
    let peer_ip = tcp.peer_addr().ok().map(|address| address.ip());
    let mut stream: BoxedStream = Box::new(tcp);

    if proxy.scheme == "https" {
        stream = handshake(stream, &TlsOptions::new(&proxy.host, true)).await?.0;
    }

    ProxyTunnel::establish(&mut stream, &proxy, host, port).await?;

    secure(stream, peer_ip, tls).await.map_err(|error| match tls {
        Some(_) => ProbeError::new(format!("TLS handshake through the proxy failed: {error}")),
        None => error,
    })
}

async fn secure(
    stream: BoxedStream,
    peer_ip: Option<IpAddr>,
    tls: Option<&TlsOptions>,
) -> Result<DialedStream, ProbeError> {
    let Some(options) = tls else {
        return Ok(DialedStream {
            stream,
            peer_ip,
            peer_certificates: Vec::new(),
        });
    };

    let (stream, peer_certificates) = handshake(stream, options).await?;

    Ok(DialedStream {
        stream,
        peer_ip,
        peer_certificates,
    })
}

/// Connect to the first reachable address of `host` in the requested family.
pub async fn connect_tcp(host: &str, port: u16, family: IpFamily) -> Result<TcpStream, ProbeError> {
    let mut last_error = None;

    for address in resolve(host, port, family).await? {
        match TcpStream::connect(address).await {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = Some(error),
        }
    }

    Err(last_error.map_or_else(|| ProbeError::new("Connection failed"), ProbeError::from))
}

/// Resolve `host` to socket addresses, keeping only those in the requested family.
pub async fn resolve(host: &str, port: u16, family: IpFamily) -> Result<Vec<SocketAddr>, ProbeError> {
    let host = unbracket(host);
    let addresses = tokio::net::lookup_host((host, port))
        .await
        .map_err(|error| ProbeError::new(format!("Could not resolve host {host}: {}", io_message(&error))))?;

    let addresses: Vec<SocketAddr> = addresses
        .filter(|address| family_allows(family, address.ip()))
        .collect();

    if addresses.is_empty() {
        return Err(ProbeError::new(format!(
            "Could not resolve host {host} to an {} address",
            family.as_str()
        )));
    }

    Ok(addresses)
}

pub(crate) fn family_allows(family: IpFamily, ip: IpAddr) -> bool {
    match family {
        IpFamily::Ipv4 => ip.is_ipv4(),
        IpFamily::Ipv6 => ip.is_ipv6(),
        IpFamily::Any => true,
    }
}
