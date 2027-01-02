use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::actions::{CheckMonitor, CheckTransports};
use app::checking::{
    DatabaseTransport, DatabaseUrl, DnsOutcome, DnsTransport, DomainExpirationReader, ProbeResult, ProxyConfig,
    SocketOutcome, TcpTransport, TlsCertificateReader, TlsTransport, UdpTransport, WebSocketRequest,
    WebSocketTransport,
};
use app::enums::{BodyEncoding, DnsQueryType, HttpMethod, IpFamily, MonitorType, StartTls};
use app::models::{Monitor, MonitorCondition};
use async_trait::async_trait;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn in_seconds(seconds: i64) -> Timestamp {
    Timestamp::from_second(Timestamp::now().as_second() + seconds).unwrap()
}

fn strings(expressions: &[&str]) -> Vec<String> {
    expressions.iter().map(ToString::to_string).collect()
}

#[derive(Default)]
struct Fakes {
    socket: Option<SocketOutcome>,
    calls: Mutex<Vec<String>>,
    domain_expires_at: Option<Timestamp>,
    certificate_expires_at: Option<Timestamp>,
}

impl Fakes {
    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn outcome(&self) -> SocketOutcome {
        self.socket
            .clone()
            .unwrap_or_else(|| SocketOutcome::ok(5, Some("127.0.0.1".into()), None))
    }
}

#[async_trait]
impl TcpTransport for Fakes {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        _timeout: Duration,
        family: IpFamily,
        body: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome {
        self.record(format!("tcp {host} {port} {} {body:?} {proxy_url:?}", family.as_str()));
        self.outcome()
    }
}

#[async_trait]
impl TlsTransport for Fakes {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        _timeout: Duration,
        _family: IpFamily,
        verify_tls: bool,
        _body: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome {
        self.record(format!("tls {host} {port} {verify_tls} {proxy_url:?}"));
        self.outcome().with_certificate_expiry(self.certificate_expires_at)
    }

    async fn connect_with_starttls(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        family: IpFamily,
        verify_tls: bool,
        body: Option<&str>,
        proxy_url: Option<&str>,
        starttls: StartTls,
    ) -> SocketOutcome {
        if starttls != StartTls::None {
            self.record(format!("starttls {}", starttls.as_str()));
        }
        TlsTransport::connect(self, host, port, timeout, family, verify_tls, body, proxy_url).await
    }
}

#[async_trait]
impl UdpTransport for Fakes {
    async fn connect(
        &self,
        host: &str,
        port: u16,
        _timeout: Duration,
        _family: IpFamily,
        body: Option<&[u8]>,
        encoding: BodyEncoding,
    ) -> SocketOutcome {
        self.record(format!(
            "udp {host} {port} {:?} {}",
            body.map(hex::encode),
            encoding.as_str()
        ));
        self.outcome()
    }
}

#[async_trait]
impl WebSocketTransport for Fakes {
    async fn connect(&self, request: &WebSocketRequest) -> SocketOutcome {
        self.record(format!(
            "ws {} {} {} {}",
            request.host, request.port, request.path, request.secure
        ));
        self.outcome()
    }
}

#[async_trait]
impl DnsTransport for Fakes {
    async fn query(
        &self,
        resolver: &str,
        name: &str,
        query_type: DnsQueryType,
        _timeout: Duration,
        _family: IpFamily,
    ) -> DnsOutcome {
        self.record(format!("dns {resolver} {name} {}", query_type.as_str()));
        DnsOutcome::ok(3, Some(resolver.to_string()), "NOERROR", vec!["93.184.216.34".into()])
    }
}

#[async_trait]
impl DatabaseTransport for Fakes {
    async fn connect(
        &self,
        url: &DatabaseUrl,
        _timeout: Duration,
        _family: IpFamily,
        verify_tls: bool,
        command: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome {
        self.record(format!(
            "db {} {} {verify_tls} {command:?} {proxy_url:?}",
            url.scheme, url.host
        ));
        self.outcome()
    }
}

#[async_trait]
impl DomainExpirationReader for Fakes {
    async fn expires_at(&self, hostname: &str, _timeout: Duration) -> Option<Timestamp> {
        self.record(format!("domain {hostname}"));
        self.domain_expires_at
    }
}

#[async_trait]
impl TlsCertificateReader for Fakes {
    async fn expires_at(
        &self,
        host: &str,
        port: u16,
        _timeout: Duration,
        _proxy_url: Option<&str>,
    ) -> Option<Timestamp> {
        self.record(format!("certificate {host} {port}"));
        self.certificate_expires_at
    }
}

fn checker(fakes: &Arc<Fakes>) -> CheckMonitor {
    CheckMonitor::new(CheckTransports {
        tcp: fakes.clone(),
        tls: fakes.clone(),
        udp: fakes.clone(),
        web_socket: fakes.clone(),
        dns: fakes.clone(),
        mysql: fakes.clone(),
        redis: fakes.clone(),
        postgres: fakes.clone(),
        domains: fakes.clone(),
        certificates: fakes.clone(),
        proxy: ProxyConfig::default(),
        ..CheckTransports::default()
    })
}

async fn probe(monitor: &Monitor, expressions: &[&str]) -> (ProbeResult, Arc<Fakes>) {
    probe_with(Fakes::default(), monitor, expressions).await
}

async fn probe_with(fakes: Fakes, monitor: &Monitor, expressions: &[&str]) -> (ProbeResult, Arc<Fakes>) {
    let fakes = Arc::new(fakes);
    let result = checker(&fakes).probe(monitor, &strings(expressions)).await;

    (result, fakes)
}

/// A one-route-per-response HTTP server; returns its base URL and the raw requests it received.
async fn http_server(routes: Vec<(&'static str, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = requests.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];

            loop {
                let read = socket.read(&mut chunk).await.unwrap_or(0);
                raw.extend(&chunk[..read]);
                let text = String::from_utf8_lossy(&raw).to_string();

                if read == 0 {
                    break;
                }

                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text[..end]
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);

                    if raw.len() >= end + 4 + length {
                        break;
                    }
                }
            }

            let request = String::from_utf8_lossy(&raw).to_string();
            let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
            recorded.lock().unwrap().push(request);

            let response = routes.iter().find(|(route, _)| *route == path).map_or(
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n",
                |(_, response)| response,
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });

    (base, requests)
}

async fn monitor(monitor_type: MonitorType, target: &str) -> Monitor {
    create!(Monitor {
        name: "Probe target",
        monitor_type,
        target,
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn passes_http_checks_when_conditions_match(_app: Application) -> laravel::Result<()> {
    let (base, requests) = http_server(vec![(
        "/health",
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"status\":\"UP\"}",
    )])
    .await;
    let target = format!("{base}/health");
    let monitor = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: target.as_str(),
        method: HttpMethod::Post,
        request_headers: r#"{"X-Token":"secret"}"#,
        request_body: r#"{"ping":true}"#,
    })
    .await?;

    let (result, _) = probe(
        &monitor,
        &["[STATUS] == 200", "[BODY].status == UP", "[RESPONSE_TIME] < 5000"],
    )
    .await;

    assert!(result.success, "{:?}", result.message);
    assert!(result.connected);
    assert_eq!(result.http_status, Some(200));
    assert_eq!(result.resolved_ip.as_deref(), Some("127.0.0.1"));
    assert_eq!(result.response_body.as_deref(), Some(r#"{"status":"UP"}"#));
    assert_eq!(result.message, None);
    assert_eq!(result.condition_results.len(), 3);

    let request = requests.lock().unwrap()[0].to_ascii_lowercase();
    assert!(request.starts_with("post /health http/1.1"), "{request}");
    assert!(request.contains("x-token: secret"), "{request}");
    assert!(request.contains("user-agent: nominal"), "{request}");
    assert!(request.ends_with(r#"{"ping":true}"#), "{request}");

    Ok(())
}

#[laravel::test]
async fn fails_http_checks_with_the_first_failed_condition(_app: Application) {
    let (base, _) = http_server(vec![(
        "/",
        "HTTP/1.1 500 Server Error\r\nContent-Length: 4\r\n\r\noops",
    )])
    .await;
    let monitor = monitor(MonitorType::Http, &format!("{base}/")).await;

    let (result, _) = probe(&monitor, &["[CONNECTED] == true", "[STATUS] == 200"]).await;

    assert!(!result.success);
    assert!(result.connected);
    assert_eq!(result.http_status, Some(500));
    assert_eq!(result.message.as_deref(), Some("Condition failed: [STATUS] == 200"));
}

#[laravel::test]
async fn applies_default_success_rules_without_conditions(_app: Application) {
    let (base, _) = http_server(vec![
        ("/ok", "HTTP/1.1 204 No Content\r\n\r\n"),
        ("/down", "HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\n\r\n"),
    ])
    .await;

    let (ok, _) = probe(&monitor(MonitorType::Http, &format!("{base}/ok")).await, &[]).await;
    let (down, _) = probe(&monitor(MonitorType::Http, &format!("{base}/down")).await, &[]).await;

    assert!(ok.success);
    assert!(!down.success);
    assert_eq!(down.message.as_deref(), Some("Check failed."));
}

#[laravel::test]
async fn reports_connection_errors_as_failed_checks(_app: Application) {
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let monitor = monitor(MonitorType::Http, &format!("http://127.0.0.1:{port}/")).await;

    let (result, _) = probe(&monitor, &["[STATUS] == 200"]).await;

    assert!(!result.success);
    assert!(!result.connected);
    assert_eq!(result.http_status, None);
    assert!(result.latency_ms.is_some());
    assert!(result.message.as_deref().is_some_and(|message| !message.is_empty()));
    assert!(!result.condition_results[0].passed);
}

#[laravel::test]
async fn wraps_graphql_query_bodies_as_json(_app: Application) -> laravel::Result<()> {
    let (base, requests) = http_server(vec![("/graphql", "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")]).await;
    let target = format!("{base}/graphql");
    let monitor = create!(Monitor {
        name: "GraphQL",
        monitor_type: MonitorType::GraphQl,
        target: target.as_str(),
        method: HttpMethod::Post,
        request_body: "{ health }",
    })
    .await?;

    let (result, _) = probe(&monitor, &[]).await;
    let request = requests.lock().unwrap()[0].clone();

    assert!(result.success, "{:?}", result.message);
    assert!(
        request.to_ascii_lowercase().contains("content-type: application/json"),
        "{request}"
    );
    assert!(request.ends_with(r#"{"query":"{ health }"}"#), "{request}");

    Ok(())
}

#[laravel::test]
async fn asserts_the_location_header_when_redirects_are_not_followed(_app: Application) -> laravel::Result<()> {
    let (base, _) = http_server(vec![(
        "/login",
        "HTTP/1.1 302 Found\r\nLocation: /app/home\r\nContent-Length: 0\r\n\r\n",
    )])
    .await;
    let target = format!("{base}/login");
    let monitor = create!(Monitor {
        name: "Login",
        monitor_type: MonitorType::Http,
        target: target.as_str(),
        follow_redirects: false,
    })
    .await?;
    let redirect = format!("[REDIRECT] == {base}/app/home");

    let (result, _) = probe(&monitor, &["[STATUS] == 302", redirect.as_str()]).await;

    assert!(result.success, "{:?}", result.message);
    assert_eq!(result.http_status, Some(302));

    Ok(())
}

#[laravel::test]
async fn asserts_the_final_url_after_following_redirects(_app: Application) {
    let (base, _) = http_server(vec![
        (
            "/login",
            "HTTP/1.1 302 Found\r\nLocation: /app/home\r\nContent-Length: 0\r\n\r\n",
        ),
        ("/app/home", "HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\nWelcome"),
    ])
    .await;
    let monitor = monitor(MonitorType::Http, &format!("{base}/login")).await;
    let redirect = format!("[REDIRECT] == pat({base}/app/*)");

    let (result, _) = probe(&monitor, &[redirect.as_str(), "[BODY] == pat(*Welcome*)"]).await;

    assert!(result.success, "{:?}", result.message);
    assert_eq!(result.http_status, Some(200));
}

#[laravel::test]
async fn looks_up_domain_expiration_only_when_a_condition_asks_for_it(_app: Application) {
    let monitor = monitor(MonitorType::Tcp, "example.com:443").await;
    let fakes = || Fakes {
        domain_expires_at: Some(in_seconds(721 * 3600)),
        ..Fakes::default()
    };

    let (passing, passing_fakes) = probe_with(fakes(), &monitor, &["[DOMAIN_EXPIRATION] > 720h"]).await;
    let (skipped, skipped_fakes) = probe_with(fakes(), &monitor, &["[CONNECTED] == true"]).await;
    let (failing, _) = probe_with(fakes(), &monitor, &["[DOMAIN_EXPIRATION] > 1000h"]).await;

    assert!(passing.success);
    assert!(passing.domain_expires_at.is_some());
    assert!(passing_fakes.calls().contains(&"domain example.com".to_string()));
    assert!(skipped.success);
    assert_eq!(skipped.domain_expires_at, None);
    assert!(!skipped_fakes.calls().iter().any(|call| call.starts_with("domain")));
    assert!(!failing.success);
    assert_eq!(
        failing.message.as_deref(),
        Some("Condition failed: [DOMAIN_EXPIRATION] > 1000h")
    );
}

#[laravel::test]
async fn passes_tcp_targets_payloads_and_proxies_to_the_transport(_app: Application) -> laravel::Result<()> {
    let monitor = create!(Monitor {
        name: "TCP",
        monitor_type: MonitorType::Tcp,
        target: "db.example.com:5432",
        request_body: "PING",
        proxy_url: "socks5://proxy.internal:1080",
        ip_family: IpFamily::Ipv4,
    })
    .await?;

    let (result, fakes) = probe(&monitor, &[]).await;

    assert!(result.success);
    assert_eq!(
        fakes.calls(),
        [r#"tcp db.example.com 5432 ipv4 Some("PING") Some("socks5://proxy.internal:1080")"#]
    );

    Ok(())
}

#[laravel::test]
async fn fails_socket_checks_with_the_transport_or_parse_error(_app: Application) {
    let refused = Fakes {
        socket: Some(SocketOutcome::failed(Some(3), "Connection refused", None)),
        ..Fakes::default()
    };

    let (closed, _) = probe_with(refused, &monitor(MonitorType::Tcp, "db.example.com:5432").await, &[]).await;
    let (no_port, fakes) = probe(&monitor(MonitorType::Tcp, "db.example.com").await, &[]).await;

    assert!(!closed.success && !closed.connected);
    assert_eq!(closed.message.as_deref(), Some("Connection refused"));
    assert!(!no_port.success);
    assert!(no_port.message.is_some());
    assert!(fakes.calls().is_empty());
}

#[laravel::test]
async fn exposes_tls_certificate_expiry_and_defaults_to_port_443(_app: Application) {
    let fakes = Fakes {
        certificate_expires_at: Some(in_seconds(49 * 3600)),
        ..Fakes::default()
    };

    let (result, fakes) = probe_with(
        fakes,
        &monitor(MonitorType::Tls, "shop.example.com").await,
        &["[CERTIFICATE_EXPIRATION] > 48h"],
    )
    .await;

    assert!(result.success, "{:?}", result.message);
    assert!(result.certificate_expires_at.is_some());
    assert_eq!(fakes.calls(), ["tls shop.example.com 443 true None"]);
}

#[laravel::test]
async fn upgrades_secure_websockets_with_a_default_path(_app: Application) {
    let (result, fakes) = probe(&monitor(MonitorType::WebSocket, "wss://socket.example.com").await, &[]).await;

    assert!(result.success);
    assert_eq!(fakes.calls(), ["ws socket.example.com 443 / true"]);
}

#[laravel::test]
async fn checks_dns_rcodes_and_requires_a_query_name(_app: Application) -> laravel::Result<()> {
    let named = create!(Monitor {
        name: "DNS",
        monitor_type: MonitorType::Dns,
        target: "1.1.1.1",
        dns_query_name: " example.com ",
        dns_query_type: DnsQueryType::Aaaa,
    })
    .await?;

    let (result, fakes) = probe(&named, &["[DNS_RCODE] == NOERROR", "[BODY] == 93.184.216.34"]).await;
    let (missing, _) = probe(&monitor(MonitorType::Dns, "1.1.1.1").await, &[]).await;

    assert!(result.success, "{:?}", result.message);
    assert_eq!(result.response_body.as_deref(), Some("93.184.216.34"));
    assert_eq!(fakes.calls(), ["dns 1.1.1.1 example.com AAAA"]);
    assert!(!missing.success);
    assert_eq!(missing.message.as_deref(), Some("DNS query name is required."));

    Ok(())
}

#[laravel::test]
async fn routes_database_checks_and_decodes_json_bodies(_app: Application) -> laravel::Result<()> {
    let redis = Fakes {
        socket: Some(SocketOutcome::ok(
            4,
            Some("10.0.0.5".into()),
            Some(r#"{"pong":"PONG","dbsize":3}"#.into()),
        )),
        ..Fakes::default()
    };
    let monitor = create!(Monitor {
        name: "Cache",
        monitor_type: MonitorType::Redis,
        target: "rediss://:secret@cache.example.com:6380/0",
        request_body: "  DBSIZE  ",
    })
    .await?;

    let (result, fakes) = probe_with(redis, &monitor, &["[BODY].pong == PONG", "[BODY].dbsize > 2"]).await;
    let (mismatch, mismatch_fakes) = probe(
        &self::monitor(MonitorType::Mysql, "redis://cache.example.com").await,
        &[],
    )
    .await;

    assert!(result.success, "{:?}", result.message);
    assert_eq!(
        fakes.calls(),
        [r#"db rediss cache.example.com true Some("DBSIZE") None"#]
    );
    assert!(!mismatch.success);
    assert!(mismatch.message.is_some());
    assert!(mismatch_fakes.calls().is_empty());

    Ok(())
}

#[laravel::test]
async fn reports_invalid_conditions_as_failures(_app: Application) {
    let (result, _) = probe(&monitor(MonitorType::Tcp, "db.example.com:5432").await, &["[STATUS]"]).await;

    assert!(!result.success);
    assert!(
        result
            .message
            .as_deref()
            .is_some_and(|message| message.starts_with("Invalid condition"))
    );
}

#[laravel::test]
async fn judges_heartbeats_from_received_pings(_app: Application) {
    let mut monitor = monitor(MonitorType::Heartbeat, "heartbeat").await;
    let checker = checker(&Arc::new(Fakes::default()));

    let missing = checker.probe(&monitor, &[]).await;

    monitor.last_heartbeat_at = Some(in_seconds(-10));
    let fresh = checker.probe(&monitor, &[]).await;

    monitor.heartbeat_started_at = Some(in_seconds(-5));
    let running = checker.probe(&monitor, &[]).await;

    monitor.heartbeat_started_at = Some(in_seconds(-120));
    let hung = checker.probe(&monitor, &[]).await;

    assert!(!missing.success);
    assert_eq!(missing.message.as_deref(), Some("Heartbeat not received"));
    assert!(fresh.success);
    assert_eq!(fresh.latency_ms, Some(0));
    assert!(running.success);
    assert!(running.latency_ms.is_some_and(|ms| ms >= 5000));
    assert!(!hung.success);
    assert_eq!(hung.message.as_deref(), Some("Heartbeat started but not finished"));

    monitor.heartbeat_grace_seconds = 120;
    assert!(checker.probe(&monitor, &[]).await.success);
    monitor.heartbeat_started_at = None;
    monitor.last_heartbeat_at = Some(in_seconds(-120));
    assert!(checker.probe(&monitor, &[]).await.success);
    monitor.last_heartbeat_at = Some(in_seconds(-200));
    assert!(!checker.probe(&monitor, &[]).await.success);
}

#[laravel::test]
async fn decodes_json_replies_from_socket_checks(_app: Application) {
    for (kind, target) in [
        (MonitorType::Tcp, "tcp://example.com:9000"),
        (MonitorType::Tls, "tls://example.com:9000"),
        (MonitorType::Udp, "udp://example.com:9000"),
        (MonitorType::WebSocket, "wss://example.com"),
    ] {
        let fakes = Fakes {
            socket: Some(SocketOutcome::ok(
                4,
                None,
                Some(r#"{"status":"ok","items":[1,2]}"#.into()),
            )),
            ..Fakes::default()
        };
        let (result, _) = probe_with(
            fakes,
            &monitor(kind, target).await,
            &[
                "[BODY].status == ok",
                "len([BODY].items) == 2",
                r#"[BODY] == pat(*"status":"ok"*)"#,
            ],
        )
        .await;

        assert!(result.success, "{target}: {:?}", result.message);
    }
}

#[laravel::test]
async fn chooses_starttls_from_the_port_or_the_setting(_app: Application) {
    let mut monitor = monitor(MonitorType::Tls, "tls://db.example.com:5432").await;
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(
        fakes.calls(),
        ["starttls postgres", "tls db.example.com 5432 true None"]
    );

    monitor.starttls = StartTls::None;
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(fakes.calls(), ["tls db.example.com 5432 true None"]);

    monitor.starttls = StartTls::Smtp;
    monitor.target = "mail.example.com".into();
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(fakes.calls(), ["starttls smtp", "tls mail.example.com 587 true None"]);
}

#[laravel::test]
async fn sends_binary_udp_payloads_and_ntp_requests(_app: Application) {
    let mut monitor = monitor(MonitorType::Udp, "udp://time.example.com:123").await;
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(
        fakes.calls(),
        [format!(r#"udp time.example.com 123 Some("1b{}") hex"#, "00".repeat(47))]
    );

    monitor.target = "udp://time.example.com:9000".into();
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(fakes.calls(), ["udp time.example.com 9000 None text"]);

    monitor.request_body_encoding = BodyEncoding::Hex;
    monitor.request_body = Some("0x00 ff".into());
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(fakes.calls(), [r#"udp time.example.com 9000 Some("00ff") hex"#]);

    monitor.request_body_encoding = BodyEncoding::Base64;
    monitor.request_body = Some("AP8=".into());
    let (_, fakes) = probe(&monitor, &[]).await;
    assert_eq!(fakes.calls(), [r#"udp time.example.com 9000 Some("00ff") base64"#]);
}

#[laravel::test]
async fn handle_loads_conditions_in_sort_order(_app: Application) -> laravel::Result<()> {
    let mut monitor = monitor(MonitorType::Tcp, "db.example.com:5432").await;
    create!(MonitorCondition {
        monitor_id: monitor.id,
        expression: "[RESPONSE_TIME] < 1",
        sort: 1,
    })
    .await?;
    create!(MonitorCondition {
        monitor_id: monitor.id,
        expression: "[CONNECTED] == true",
        sort: 0,
    })
    .await?;

    let result = checker(&Arc::new(Fakes::default())).handle(&mut monitor).await?;

    let expressions: Vec<_> = result
        .condition_result_list()
        .into_iter()
        .map(|condition| condition.expression)
        .collect();
    assert_eq!(expressions, ["[CONNECTED] == true", "[RESPONSE_TIME] < 1"]);
    assert!(!result.success);
    assert_eq!(result.message.as_deref(), Some("Condition failed: [RESPONSE_TIME] < 1"));

    Ok(())
}

#[laravel::test]
async fn reads_only_the_start_of_oversized_bodies(_app: Application) {
    let limit = app::checking::MAX_BODY_BYTES;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\nstart{}end",
        limit + 8,
        "x".repeat(limit)
    );
    let (base, _) = http_server(vec![("/", response.leak())]).await;

    let (result, _) = probe(&monitor(MonitorType::Http, &base).await, &["[STATUS] == 200"]).await;

    assert!(result.success, "{:?}", result.message);
    let body = result.response_body.unwrap();
    assert_eq!(body.len(), limit);
    assert!(body.starts_with("start"));
}

/// Answers only once the server has accepted the HTTP connection, and tells it to go on.
struct Rendezvous(Arc<tokio::sync::Barrier>);

#[async_trait]
impl TlsCertificateReader for Rendezvous {
    async fn expires_at(&self, _: &str, _: u16, _: Duration, _: Option<&str>) -> Option<Timestamp> {
        self.0.wait().await;
        Some(in_seconds(86_400 * 30))
    }
}

#[laravel::test]
async fn reads_the_certificate_alongside_the_request(_app: Application) {
    let barrier = Arc::new(tokio::sync::Barrier::new(2));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let target = format!("https://{}", listener.local_addr().unwrap());
    let server = barrier.clone();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        server.wait().await;
        drop(socket);
    });
    let checker = CheckMonitor::new(CheckTransports {
        certificates: Arc::new(Rendezvous(barrier)),
        ..CheckTransports::default()
    });
    let monitor = monitor(MonitorType::Http, &target).await;

    let result = tokio::time::timeout(Duration::from_secs(5), checker.probe(&monitor, &[]))
        .await
        .expect("the certificate read runs during the request");

    assert!(result.certificate_expires_at.is_some());
}
