use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::checking::{
    DomainExpirationReader, DomainHostname, JsonClient, ProbeError, RdapThenWhoisDomainExpirationReader, WhoisClient,
    WhoisTransport,
};
use async_trait::async_trait;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(1);

struct FakeJson {
    responses: Mutex<VecDeque<Option<Value>>>,
    urls: Mutex<Vec<String>>,
}

#[async_trait]
impl JsonClient for FakeJson {
    async fn get_json(&self, url: &str, _timeout: Duration) -> Option<Value> {
        self.urls.lock().unwrap().push(url.to_string());

        self.responses.lock().unwrap().pop_front().flatten()
    }
}

struct FakeWhois(String);

#[async_trait]
impl WhoisTransport for FakeWhois {
    async fn query(&self, _server: &str, _query: &str, _timeout: Duration) -> Result<String, ProbeError> {
        Ok(self.0.clone())
    }
}

fn reader(responses: Vec<Option<Value>>, whois: &str) -> (RdapThenWhoisDomainExpirationReader, Arc<FakeJson>) {
    let http = Arc::new(FakeJson {
        responses: Mutex::new(responses.into()),
        urls: Mutex::new(Vec::new()),
    });
    let whois = WhoisClient::new(Arc::new(FakeWhois(whois.to_string())));

    (RdapThenWhoisDomainExpirationReader::new(whois, http.clone()), http)
}

fn bootstrap() -> Option<Value> {
    Some(json!({ "services": [[["com", "net"], ["https://rdap.example/com/"]]] }))
}

fn in_days(days: i64) -> Timestamp {
    Timestamp::from_second(Timestamp::now().as_second() + days * 86400).unwrap()
}

#[test]
fn extracts_a_hostname_from_http_socket_and_ping_targets() {
    let cases = [
        ("https://example.com/health", Some("example.com")),
        ("https://www.example.org:8443/status", Some("www.example.org")),
        ("icmp://example.net", Some("example.net")),
        ("example.com", Some("example.com")),
        ("example.com:443", Some("example.com")),
        ("tcp://db.example.com:5432", Some("db.example.com")),
        ("wss://socket.example.com/ws", Some("socket.example.com")),
        ("tls://shop.example.com:443", Some("shop.example.com")),
        ("1.1.1.1", None),
        ("https://127.0.0.1/health", None),
        ("localhost", None),
        ("", None),
    ];

    for (target, expected) in cases {
        assert_eq!(DomainHostname::from_target(target).as_deref(), expected, "{target}");
    }
}

#[laravel::test]
async fn reads_domain_expiration_from_rdap(_app: Application) {
    let expires = in_days(400);
    let (reader, http) = reader(
        vec![
            bootstrap(),
            Some(json!({ "events": [
                { "eventAction": "registration", "eventDate": "2020-01-01T00:00:00Z" },
                { "eventAction": "expiration", "eventDate": expires.to_string() },
            ] })),
        ],
        "",
    );

    assert_eq!(
        reader.expires_at("example.com", TIMEOUT).await.map(|at| at.as_second()),
        Some(expires.as_second())
    );
    assert_eq!(
        http.urls.lock().unwrap().as_slice(),
        [
            "https://data.iana.org/rdap/dns.json".to_string(),
            "https://rdap.example/com/domain/example.com".to_string(),
        ]
    );
}

#[laravel::test]
async fn falls_back_to_whois_when_rdap_has_no_expiration_event(_app: Application) {
    let (reader, _) = reader(
        vec![
            bootstrap(),
            Some(json!({ "events": [{ "eventAction": "registration", "eventDate": "2020-01-01T00:00:00Z" }] })),
        ],
        "Registry Expiry Date: 2029-02-02T00:00:00Z\n",
    );

    let expires = reader.expires_at("example.com", TIMEOUT).await.unwrap();

    assert_eq!(expires.to_string(), "2029-02-02T00:00:00Z");
}

#[laravel::test]
async fn reuses_a_cached_expiration_instead_of_querying_again(_app: Application) {
    let expires = in_days(400);
    let (reader, http) = reader(
        vec![
            bootstrap(),
            Some(json!({ "events": [{ "eventAction": "expiration", "eventDate": expires.to_string() }] })),
            None,
        ],
        "",
    );

    let first = reader.expires_at("example.com", TIMEOUT).await;
    let second = reader.expires_at("example.com", TIMEOUT).await;

    assert_eq!(first.map(|at| at.as_second()), Some(expires.as_second()));
    assert_eq!(second, first);
    assert_eq!(http.urls.lock().unwrap().len(), 2);
}
