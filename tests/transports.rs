use std::time::Duration;

use app::checking::{
    DatabaseTransport, DatabaseUrl, DnsTransport, RedisProtocol, RespRedisTransport, RespValue, SqlxPostgresTransport,
    StreamTcpTransport, StreamWebSocketTransport, TcpTransport, TokioUdpTransport, UdpDnsTransport, UdpTransport,
    WebSocketRequest, WebSocketTransport,
};
use app::enums::{BodyEncoding, DnsQueryType, IpFamily, MonitorType};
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
        .connect(
            "127.0.0.1",
            port,
            TIMEOUT,
            IpFamily::Any,
            Some(b"ping"),
            BodyEncoding::Text,
        )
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
                "INFO" => b"$84\r\n# Server\r\nredis_version:7.2.4\r\nredis_mode:standalone\r\n\r\n# Replication\r\nrole:master\r\n\r\n",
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
        Some(r#"{"pong":true,"redis_version":"7.2.4","redis_mode":"standalone","role":"master","dbsize":42}"#)
    );

    drop(outcome);
    let commands = server.await.unwrap();
    assert_eq!(commands[0], ["AUTH", "secret"]);
    assert_eq!(commands[1], ["SELECT", "2"]);
    assert!(commands.contains(&vec!["INFO".to_string()]));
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

#[tokio::test]
async fn tcp_transport_reads_a_whole_json_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let reply = format!(r#"{{"padding":"{}","status":"ok"}}"#, "x".repeat(3000));
    let sent = reply.clone();

    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0u8; 16];
        let _ = socket.read(&mut buffer).await;
        let (head, tail) = sent.as_bytes().split_at(500);
        socket.write_all(head).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        socket.write_all(tail).await.unwrap();
        let _ = socket.read(&mut buffer).await;
    });

    let outcome = StreamTcpTransport::default()
        .connect("127.0.0.1", port, TIMEOUT, IpFamily::Any, Some("hello"), None)
        .await;

    assert_eq!(outcome.body, Some(reply));
}

#[tokio::test]
async fn udp_transport_returns_binary_replies_in_the_request_encoding() {
    for (encoding, expected) in [(BodyEncoding::Hex, "00ff10"), (BodyEncoding::Base64, "AP8Q")] {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut buffer = [0u8; 64];
            let (read, peer) = server.recv_from(&mut buffer).await.unwrap();
            server.send_to(&buffer[..read], peer).await.unwrap();
        });

        let body = encoding.decode(expected).unwrap();
        let outcome = TokioUdpTransport
            .connect("127.0.0.1", port, TIMEOUT, IpFamily::Any, Some(&body), encoding)
            .await;

        assert_eq!(outcome.body.as_deref(), Some(expected));
    }
}

/// CI runs both databases side by side, so the MySQL run checks the PostgreSQL server too.
#[tokio::test]
async fn postgres_custom_queries_decode_every_column_type() {
    let configured = std::env::var("DATABASE_URL").unwrap_or_default();
    let target = if configured.starts_with("postgres") {
        configured
    } else if std::env::var("CI").is_ok() {
        "postgres://postgres:password@127.0.0.1:5432/laravel".into()
    } else {
        return;
    };
    let url = DatabaseUrl::parse(&target, MonitorType::Postgres).unwrap();
    let sql = "SELECT true AS flag, 7::int2 AS small, 9000000000::int8 AS big, 42::oid AS oid,
        1.5::float8 AS ratio, 1.50::numeric(5,2) AS amount, 'text'::varchar AS label, NULL::int AS missing,
        interval '90 minutes' AS lag, ARRAY[1,2,3] AS list, '10.0.0.1'::inet AS address,
        '{\"x\":1}'::jsonb AS doc, '{\"x\":1}'::json AS raw, 'a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11'::uuid AS id,
        '2026-12-01 10:20:30'::timestamp AS at, '2026-12-01 10:20:30+02'::timestamptz AS zoned,
        '2026-12-01'::date AS day, '10:20:30.5'::time AS clock, '\\x6869'::bytea AS bytes,
        'infinity'::timestamp AS forever, 'pg_class'::regclass AS relation, '[1,5)'::int4range AS span";

    let outcome = SqlxPostgresTransport
        .connect(&url, Duration::from_secs(10), IpFamily::Any, false, Some(sql), None)
        .await;
    assert!(outcome.connected, "{:?}", outcome.message);
    let body: serde_json::Value = serde_json::from_str(outcome.body.as_deref().unwrap()).unwrap();

    assert_eq!(
        body["result"],
        serde_json::json!({
            "flag": true, "small": 7, "big": 9_000_000_000_i64, "oid": 42, "ratio": 1.5, "amount": "1.50",
            "label": "text", "missing": null, "lag": "01:30:00", "list": "{1,2,3}", "address": "10.0.0.1",
            "doc": "{\"x\": 1}", "raw": "{\"x\":1}", "id": "a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11",
            "at": "2026-12-01 10:20:30", "zoned": "2026-12-01 08:20:30+00", "day": "2026-12-01",
            "clock": "10:20:30.500000", "bytes": "hi", "forever": "infinity", "relation": "pg_class",
            "span": "[1,5)",
        })
    );

    let outcome = SqlxPostgresTransport
        .connect(
            &url,
            Duration::from_secs(10),
            IpFamily::Any,
            false,
            Some("SELECT 1 WHERE false"),
            None,
        )
        .await;
    assert_eq!(outcome.body.as_deref(), Some(r#"{"result":{"rowCount":0}}"#));
}
