use std::time::Duration;

use app::checking::{
    DatabaseTransport, DatabaseUrl, DnsTransport, RedisProtocol, RespRedisTransport, RespValue, StreamTcpTransport,
    StreamWebSocketTransport, TcpTransport, TokioUdpTransport, UdpDnsTransport, UdpTransport, WebSocketRequest,
    WebSocketTransport,
};
use app::enums::{DnsQueryType, IpFamily, MonitorType};
use futures::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream, UdpSocket};

const TIMEOUT: Duration = Duration::from_secs(2);

async fn echo_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buffer = [0u8; 1024];

                while let Ok(read) = socket.read(&mut buffer).await {
                    if read == 0 || socket.write_all(&buffer[..read]).await.is_err() {
                        break;
                    }
                }
            });
        }
    });

    port
}

fn closed_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test]
async fn tcp_transport_connects_and_reads_the_reply_to_its_payload() {
    let port = echo_server().await;

    let outcome = StreamTcpTransport::default()
        .connect("127.0.0.1", port, TIMEOUT, IpFamily::Any, Some("hello"), None)
        .await;

    assert!(outcome.connected, "{:?}", outcome.message);
    assert_eq!(outcome.ip.as_deref(), Some("127.0.0.1"));
    assert_eq!(outcome.body.as_deref(), Some("hello"));
}

#[tokio::test]
async fn tcp_transport_reports_refused_connections() {
    let outcome = StreamTcpTransport::default()
        .connect("127.0.0.1", closed_port(), TIMEOUT, IpFamily::Any, None, None)
        .await;

    assert!(!outcome.connected);
    assert!(outcome.message.is_some());
}

#[tokio::test]
async fn tcp_transport_honors_the_ip_family() {
    let port = echo_server().await;

    let outcome = StreamTcpTransport::default()
        .connect("127.0.0.1", port, TIMEOUT, IpFamily::Ipv6, None, None)
        .await;

    assert!(!outcome.connected);
}

#[tokio::test]
async fn tcp_transport_tunnels_through_an_http_connect_proxy() {
    let target = echo_server().await;
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy_port = proxy.local_addr().unwrap().port();

    let connect_line = tokio::spawn(async move {
        let (mut client, _) = proxy.accept().await.unwrap();
        let mut request = Vec::new();
        let mut byte = [0u8; 1];

        while !request.ends_with(b"\r\n\r\n") {
            client.read_exact(&mut byte).await.unwrap();
            request.push(byte[0]);
        }

        let request = String::from_utf8(request).unwrap();
        let authority = request.split_whitespace().nth(1).unwrap().to_string();
        let mut upstream = TcpStream::connect(&authority).await.unwrap();
        client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .unwrap();
        tokio::spawn(async move {
            let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
        });

        request.lines().next().unwrap().to_string()
    });

    let outcome = StreamTcpTransport::default()
        .connect(
            "127.0.0.1",
            target,
            TIMEOUT,
            IpFamily::Any,
            Some("through the tunnel"),
            Some(&format!("http://127.0.0.1:{proxy_port}")),
        )
        .await;

    assert!(outcome.connected, "{:?}", outcome.message);
    assert_eq!(outcome.body.as_deref(), Some("through the tunnel"));
    assert_eq!(
        connect_line.await.unwrap(),
        format!("CONNECT 127.0.0.1:{target} HTTP/1.1")
    );
}

#[tokio::test]
async fn udp_transport_sends_a_datagram_and_reads_the_reply() {
    let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();

    tokio::spawn(async move {
        let mut buffer = [0u8; 1024];
        let (read, peer) = server.recv_from(&mut buffer).await.unwrap();
        server.send_to(&buffer[..read], peer).await.unwrap();
    });

    let outcome = TokioUdpTransport
        .connect("127.0.0.1", port, TIMEOUT, IpFamily::Any, Some("ping"))
        .await;

    assert!(outcome.connected, "{:?}", outcome.message);
    assert_eq!(outcome.body.as_deref(), Some("ping"));
}

#[tokio::test]
async fn dns_transport_queries_a_resolver_over_udp() {
    let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();

    tokio::spawn(async move {
        let mut buffer = [0u8; 512];
        let (read, peer) = server.recv_from(&mut buffer).await.unwrap();
        let query = &buffer[..read];
        let mut reply = query[..2].to_vec();
        reply.extend([0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0]);
        reply.extend(&query[12..]);
        reply.extend([0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
        server.send_to(&reply, peer).await.unwrap();
    });

    let outcome = UdpDnsTransport
        .query(
            &format!("127.0.0.1:{port}"),
            "example.com",
            DnsQueryType::A,
            TIMEOUT,
            IpFamily::Any,
        )
        .await;

    assert!(outcome.connected, "{:?}", outcome.message);
    assert_eq!(outcome.rcode.as_deref(), Some("NOERROR"));
    assert_eq!(outcome.answers, ["93.184.216.34"]);
    assert_eq!(outcome.body().as_deref(), Some("93.184.216.34"));
}

#[tokio::test]
async fn dns_transport_times_out_without_a_reply() {
    let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();

    let outcome = UdpDnsTransport
        .query(
            &format!("127.0.0.1:{port}"),
            "example.com",
            DnsQueryType::A,
            Duration::from_millis(200),
            IpFamily::Any,
        )
        .await;

    drop(server);
    assert!(!outcome.connected);
    assert_eq!(outcome.message.as_deref(), Some("DNS query timed out"));
}

async fn redis_server() -> (u16, tokio::task::JoinHandle<Vec<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let handle = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut socket = BufReader::new(socket);
        let mut commands = Vec::new();

        while let Ok(RespValue::Array(items)) = RedisProtocol::decode(&mut socket).await {
            let command: Vec<String> = items
                .iter()
                .map(|item| item.as_str().unwrap_or_default().to_string())
                .collect();
            let reply: &[u8] = match command[0].as_str() {
                "AUTH" | "SELECT" => b"+OK\r\n",
                "PING" => b"+PONG\r\n",
                "INFO" => b"$54\r\n# Server\r\nredis_version:7.2.4\r\nredis_mode:standalone\r\n\r\n",
                "DBSIZE" => b":42\r\n",
                _ => b"-ERR unknown command\r\n",
            };
            commands.push(command);
            socket.get_mut().write_all(reply).await.unwrap();
        }

        commands
    });

    (port, handle)
}

#[tokio::test]
async fn redis_transport_authenticates_and_reports_server_info() {
    let (port, server) = redis_server().await;
    let url = DatabaseUrl::parse(&format!("redis://:secret@127.0.0.1:{port}/2"), MonitorType::Redis).unwrap();

    let outcome = RespRedisTransport::default()
        .connect(&url, TIMEOUT, IpFamily::Any, true, None, None)
        .await;

    assert!(outcome.connected, "{:?}", outcome.message);
    assert_eq!(
        outcome.body.as_deref(),
        Some(r#"{"pong":true,"redis_version":"7.2.4","redis_mode":"standalone","dbsize":42}"#)
    );

    drop(outcome);
    let commands = server.await.unwrap();
    assert_eq!(commands[0], ["AUTH", "secret"]);
    assert_eq!(commands[1], ["SELECT", "2"]);
}

#[tokio::test]
async fn redis_transport_surfaces_command_errors() {
    let (port, _server) = redis_server().await;
    let url = DatabaseUrl::parse(&format!("redis://127.0.0.1:{port}"), MonitorType::Redis).unwrap();

    let outcome = RespRedisTransport::default()
        .connect(&url, TIMEOUT, IpFamily::Any, true, Some("FLUSHALL now"), None)
        .await;

    assert!(!outcome.connected);
    assert_eq!(outcome.message.as_deref(), Some("ERR unknown command"));
}

#[tokio::test]
async fn websocket_transport_upgrades_and_reads_the_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();

        if let Some(Ok(message)) = socket.next().await {
            socket.send(message).await.unwrap();
        }
    });

    let outcome = StreamWebSocketTransport::default()
        .connect(&WebSocketRequest {
            host: "127.0.0.1".into(),
            port,
            path: "/ws".into(),
            secure: false,
            timeout: TIMEOUT,
            family: IpFamily::Any,
            verify_tls: true,
            headers: Default::default(),
            body: Some("hello".into()),
            proxy_url: None,
        })
        .await;

    assert!(outcome.connected, "{:?}", outcome.message);
    assert_eq!(outcome.body.as_deref(), Some("hello"));
}

#[tokio::test]
async fn websocket_transport_fails_when_the_upgrade_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0u8; 1024];
        let _ = socket.read(&mut buffer).await;
        let _ = socket
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
            .await;
    });

    let outcome = StreamWebSocketTransport::default()
        .connect(&WebSocketRequest {
            host: "127.0.0.1".into(),
            port,
            path: "/".into(),
            secure: false,
            timeout: TIMEOUT,
            family: IpFamily::Any,
            verify_tls: true,
            headers: Default::default(),
            body: None,
            proxy_url: None,
        })
        .await;

    assert!(!outcome.connected);
    assert_eq!(outcome.message.as_deref(), Some("WebSocket upgrade failed."));
}
