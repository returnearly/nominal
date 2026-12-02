use std::net::IpAddr;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::url_parts::is_ipv6;
use super::{ProbeError, ProxyUrl};

/// Negotiates an HTTP CONNECT or SOCKS tunnel to `host:port` over an already-open proxy connection.
pub struct ProxyTunnel;

impl ProxyTunnel {
    pub async fn establish<S>(stream: &mut S, proxy: &ProxyUrl, host: &str, port: u16) -> Result<(), ProbeError>
    where
        S: AsyncRead + AsyncWrite + Unpin + ?Sized,
    {
        if proxy.is_http() {
            return http_connect(stream, proxy, host, port).await;
        }

        match proxy.scheme.as_str() {
            "socks4" | "socks4a" => socks4(stream, proxy, host, port).await,
            _ => socks5(stream, proxy, host, port).await,
        }
    }
}

async fn http_connect<S>(stream: &mut S, proxy: &ProxyUrl, host: &str, port: u16) -> Result<(), ProbeError>
where
    S: AsyncRead + AsyncWrite + Unpin + ?Sized,
{
    let authority = authority(host, port);
    let mut lines = vec![format!("CONNECT {authority} HTTP/1.1"), format!("Host: {authority}")];

    if let Some(authorization) = proxy.basic_authorization() {
        lines.push(format!("Proxy-Authorization: {authorization}"));
    }

    lines.push("Proxy-Connection: Keep-Alive".into());

    write(stream, format!("{}\r\n\r\n", lines.join("\r\n")).as_bytes()).await?;

    let raw = read_headers(stream).await?;
    let status_line = raw.split("\r\n").next().unwrap_or(&raw);

    if !is_success_status(status_line) {
        return Err(ProbeError::new(format!(
            "HTTP proxy CONNECT failed: {}",
            status_line.trim()
        )));
    }

    Ok(())
}

/// Matches `/^HTTP\/\d(?:\.\d)? 200\b/i`.
fn is_success_status(line: &str) -> bool {
    let bytes = line.as_bytes();

    if bytes.len() < 5 || !bytes[..5].eq_ignore_ascii_case(b"HTTP/") {
        return false;
    }

    let mut i = 5;

    if !bytes.get(i).is_some_and(u8::is_ascii_digit) {
        return false;
    }

    i += 1;

    if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
        i += 2;
    }

    bytes[i..].starts_with(b" 200")
        && !bytes
            .get(i + 4)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

async fn socks5<S>(stream: &mut S, proxy: &ProxyUrl, host: &str, port: u16) -> Result<(), ProbeError>
where
    S: AsyncRead + AsyncWrite + Unpin + ?Sized,
{
    let methods: &[u8] = if proxy.username.is_some() {
        b"\x05\x02\x00\x02"
    } else {
        b"\x05\x01\x00"
    };
    write(stream, methods).await?;

    let choice = read_exact(stream, 2).await?;

    if choice[0] != 0x05 {
        return Err(ProbeError::new("SOCKS5 proxy returned an invalid version."));
    }

    match choice[1] {
        0xFF => return Err(ProbeError::new("SOCKS5 proxy rejected authentication methods.")),
        0x02 => socks5_username_password(stream, proxy).await?,
        0x00 => {}
        _ => {
            return Err(ProbeError::new(
                "SOCKS5 proxy selected an unsupported authentication method.",
            ));
        }
    }

    let mut request = vec![0x05, 0x01, 0x00];
    request.extend(socks_address(proxy, host).await?);
    request.extend(port.to_be_bytes());
    write(stream, &request).await?;

    let reply = read_exact(stream, 4).await?;

    if reply[0] != 0x05 || reply[1] != 0x00 {
        return Err(ProbeError::new(format!(
            "SOCKS5 proxy CONNECT failed with code {}.",
            reply[1]
        )));
    }

    discard_socks_bind(stream, reply[3]).await
}

async fn socks5_username_password<S>(stream: &mut S, proxy: &ProxyUrl) -> Result<(), ProbeError>
where
    S: AsyncRead + AsyncWrite + Unpin + ?Sized,
{
    let username = proxy.username.as_deref().unwrap_or_default().as_bytes();
    let password = proxy.password.as_deref().unwrap_or_default().as_bytes();

    if username.len() > 255 || password.len() > 255 {
        return Err(ProbeError::new("SOCKS5 username or password is too long."));
    }

    let mut request = vec![0x01, username.len() as u8];
    request.extend(username);
    request.push(password.len() as u8);
    request.extend(password);
    write(stream, &request).await?;

    let status = read_exact(stream, 2).await?;

    if status[1] != 0x00 {
        return Err(ProbeError::new("SOCKS5 proxy authentication failed."));
    }

    Ok(())
}

async fn socks4<S>(stream: &mut S, proxy: &ProxyUrl, host: &str, port: u16) -> Result<(), ProbeError>
where
    S: AsyncRead + AsyncWrite + Unpin + ?Sized,
{
    let user = proxy.username.as_deref().unwrap_or_default().as_bytes();
    let mut request = vec![4, 1];
    request.extend(port.to_be_bytes());

    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) if proxy.scheme != "socks4a" => {
            request.extend(ip.octets());
            request.extend(user);
            request.push(0);
        }
        _ => {
            request.extend([0, 0, 0, 1]);
            request.extend(user);
            request.push(0);
            request.extend(host.as_bytes());
            request.push(0);
        }
    }

    write(stream, &request).await?;

    let reply = read_exact(stream, 8).await?;

    if reply[1] != 0x5A {
        return Err(ProbeError::new("SOCKS4 proxy CONNECT failed."));
    }

    Ok(())
}

async fn discard_socks_bind<S>(stream: &mut S, address_type: u8) -> Result<(), ProbeError>
where
    S: AsyncRead + AsyncWrite + Unpin + ?Sized,
{
    let rest = match address_type {
        0x01 => 6,
        0x04 => 18,
        0x03 => usize::from(read_exact(stream, 1).await?[0]) + 2,
        _ => return Err(ProbeError::new("SOCKS5 proxy returned an invalid address type.")),
    };

    read_exact(stream, rest).await.map(drop)
}

async fn socks_address(proxy: &ProxyUrl, host: &str) -> Result<Vec<u8>, ProbeError> {
    if !proxy.remote_dns() {
        match host.parse::<IpAddr>() {
            Ok(IpAddr::V4(ip)) => return Ok([&[0x01], &ip.octets()[..]].concat()),
            Ok(IpAddr::V6(ip)) => return Ok([&[0x04], &ip.octets()[..]].concat()),
            Err(_) => {
                if let Some(ip) = resolve_ipv4(host).await {
                    return Ok([&[0x01], &ip.octets()[..]].concat());
                }
            }
        }
    }

    if host.len() > 255 {
        return Err(ProbeError::new("SOCKS destination hostname is too long."));
    }

    Ok([&[0x03, host.len() as u8], host.as_bytes()].concat())
}

/// Like PHP's `gethostbyname()`, which only ever returns an IPv4 address.
pub(crate) async fn resolve_ipv4(host: &str) -> Option<std::net::Ipv4Addr> {
    tokio::net::lookup_host((host, 0))
        .await
        .ok()?
        .find_map(|address| match address.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        })
}

fn authority(host: &str, port: u16) -> String {
    if is_ipv6(host) {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

async fn write<S>(stream: &mut S, bytes: &[u8]) -> Result<(), ProbeError>
where
    S: AsyncWrite + Unpin + ?Sized,
{
    stream.write_all(bytes).await?;
    stream.flush().await?;

    Ok(())
}

/// Read up to the blank line ending the proxy's response headers, one byte at a time so no tunneled bytes are consumed.
async fn read_headers<S>(stream: &mut S) -> Result<String, ProbeError>
where
    S: AsyncRead + Unpin + ?Sized,
{
    let mut raw = Vec::new();
    let mut byte = [0u8; 1];

    while !raw.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte).await {
            Ok(0) | Err(_) => break,
            Ok(_) => raw.push(byte[0]),
        }
    }

    if raw.is_empty() {
        return Err(ProbeError::new("HTTP proxy closed the connection during CONNECT."));
    }

    Ok(String::from_utf8_lossy(&raw).into_owned())
}

async fn read_exact<S>(stream: &mut S, length: usize) -> Result<Vec<u8>, ProbeError>
where
    S: AsyncRead + Unpin + ?Sized,
{
    let mut buffer = vec![0u8; length];

    stream
        .read_exact(&mut buffer)
        .await
        .map_err(|_| ProbeError::new("Proxy closed the connection during the handshake."))?;

    Ok(buffer)
}
