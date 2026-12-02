use app::checking::{ProxyTunnel, ProxyUrl};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};

async fn proxy_pair(server_reply: &[u8]) -> (DuplexStream, DuplexStream) {
    let (client, mut server) = duplex(4096);
    server.write_all(server_reply).await.unwrap();

    (client, server)
}

async fn read_until(stream: &mut DuplexStream, needle: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 1024];

    while !raw.windows(needle.len()).any(|window| window == needle) {
        let read = stream.read(&mut chunk).await.unwrap();

        if read == 0 {
            break;
        }

        raw.extend(&chunk[..read]);
    }

    raw
}

async fn read_exact(stream: &mut DuplexStream, length: usize) -> Vec<u8> {
    let mut buffer = vec![0u8; length];
    stream.read_exact(&mut buffer).await.unwrap();
    buffer
}

#[tokio::test]
async fn completes_an_http_connect_handshake() {
    let (mut client, mut server) = proxy_pair(b"HTTP/1.1 200 Connection Established\r\n\r\n").await;
    let proxy = ProxyUrl::parse("http://user:secret@proxy:8080").unwrap();

    ProxyTunnel::establish(&mut client, &proxy, "example.com", 443)
        .await
        .unwrap();

    let request = String::from_utf8(read_until(&mut server, b"\r\n\r\n").await).unwrap();

    assert!(request.contains("CONNECT example.com:443 HTTP/1.1"), "{request}");
    assert!(
        request.contains("Proxy-Authorization: Basic dXNlcjpzZWNyZXQ="),
        "{request}"
    );
}

#[tokio::test]
async fn brackets_ipv6_targets_in_http_connect() {
    let (mut client, mut server) = proxy_pair(b"HTTP/1.0 200 OK\r\nVia: proxy\r\n\r\n").await;
    let proxy = ProxyUrl::parse("http://proxy:8080").unwrap();

    ProxyTunnel::establish(&mut client, &proxy, "2001:db8::1", 443)
        .await
        .unwrap();

    let request = String::from_utf8(read_until(&mut server, b"\r\n\r\n").await).unwrap();

    assert!(
        request.starts_with("CONNECT [2001:db8::1]:443 HTTP/1.1\r\n"),
        "{request}"
    );
}

#[tokio::test]
async fn fails_when_the_http_proxy_refuses_connect() {
    let (mut client, _server) = proxy_pair(b"HTTP/1.1 403 Forbidden\r\n\r\n").await;
    let proxy = ProxyUrl::parse("http://proxy:8080").unwrap();

    let error = ProxyTunnel::establish(&mut client, &proxy, "example.com", 443)
        .await
        .unwrap_err();

    assert!(error.to_string().contains("HTTP proxy CONNECT failed"), "{error}");
}

#[tokio::test]
async fn completes_a_socks5_handshake_with_remote_dns() {
    let (mut client, mut server) = proxy_pair(b"\x05\x00\x05\x00\x00\x01\x00\x00\x00\x00\x00\x00").await;
    let proxy = ProxyUrl::parse("socks5h://127.0.0.1:1080").unwrap();

    ProxyTunnel::establish(&mut client, &proxy, "example.com", 443)
        .await
        .unwrap();

    let greeting = read_exact(&mut server, 3).await;
    let connect = read_until(&mut server, &443u16.to_be_bytes()).await;

    assert_eq!(greeting, b"\x05\x01\x00");
    assert!(connect.starts_with(b"\x05\x01\x00\x03\x0bexample.com"), "{connect:?}");
}

#[tokio::test]
async fn authenticates_to_a_socks5_proxy() {
    let (mut client, mut server) = proxy_pair(b"\x05\x02\x01\x00\x05\x00\x00\x01\x00\x00\x00\x00\x00\x00").await;
    let proxy = ProxyUrl::parse("socks5://user:secret@127.0.0.1:1080").unwrap();

    ProxyTunnel::establish(&mut client, &proxy, "127.0.0.1", 443)
        .await
        .unwrap();

    assert_eq!(read_exact(&mut server, 4).await, b"\x05\x02\x00\x02");
    assert_eq!(read_exact(&mut server, 13).await, b"\x01\x04user\x06secret");
    assert_eq!(
        read_exact(&mut server, 10).await,
        b"\x05\x01\x00\x01\x7f\x00\x00\x01\x01\xbb"
    );
}

#[tokio::test]
async fn fails_when_the_socks5_proxy_rejects_the_connection() {
    let (mut client, _server) = proxy_pair(b"\x05\x00\x05\x05\x00\x01\x00\x00\x00\x00\x00\x00").await;
    let proxy = ProxyUrl::parse("socks5h://127.0.0.1:1080").unwrap();

    assert!(
        ProxyTunnel::establish(&mut client, &proxy, "example.com", 443)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn completes_a_socks4a_handshake_for_hostnames() {
    let (mut client, mut server) = proxy_pair(b"\x00\x5A\x00\x00\x00\x00\x00\x00").await;
    let proxy = ProxyUrl::parse("socks4a://127.0.0.1:1080").unwrap();

    ProxyTunnel::establish(&mut client, &proxy, "example.com", 443)
        .await
        .unwrap();

    let request = read_until(&mut server, b"example.com\0").await;

    assert!(
        request.starts_with(b"\x04\x01\x01\xbb\x00\x00\x00\x01\x00"),
        "{request:?}"
    );
}
