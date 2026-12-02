use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::checking::{ProbeError, WhoisClient, WhoisTransport};
use async_trait::async_trait;

struct FakeWhois {
    response: String,
    queries: Mutex<Vec<(String, String)>>,
}

impl FakeWhois {
    fn new(response: &str) -> Arc<Self> {
        Arc::new(Self {
            response: response.to_string(),
            queries: Mutex::new(Vec::new()),
        })
    }
}

#[async_trait]
impl WhoisTransport for FakeWhois {
    async fn query(&self, server: &str, query: &str, _timeout: Duration) -> Result<String, ProbeError> {
        self.queries
            .lock()
            .unwrap()
            .push((server.to_string(), query.to_string()));

        Ok(self.response.clone())
    }
}

fn parse(hostname: &str, text: &str) -> Option<String> {
    WhoisClient::new(FakeWhois::new(text))
        .parse(hostname, text)
        .map(|date| date.format("%Y-%m-%d").to_string())
}

#[test]
fn parses_common_whois_expiration_dates() {
    let cases = [
        (
            "example.com",
            "Domain Name: EXAMPLE.COM\nRegistry Expiry Date: 2028-08-13T04:00:00Z\n",
            "2028-08-13",
        ),
        (
            "example.org",
            "Registrar Registration Expiration Date: 2027-01-15T00:00:00Z\n",
            "2027-01-15",
        ),
        ("example.uk", "Expiry date: 23-Nov-2026\n", "2026-11-23"),
        ("example.ru", "paid-till: 2029-05-26T21:00:00Z\n", "2029-05-26"),
    ];

    for (hostname, text, expected) in cases {
        assert_eq!(parse(hostname, text).as_deref(), Some(expected), "{hostname}");
    }
}

#[test]
fn keeps_the_last_parseable_expiration_date() {
    let text = "Registrar: Example Registrar\nExpiry Date: not-a-date\nRegistry Expiry Date: 2028-04-01T00:00:00Z\n";

    assert_eq!(parse("example.com", text).as_deref(), Some("2028-04-01"));
}

#[test]
fn returns_nothing_without_an_expiration_line() {
    assert_eq!(
        parse("example.com", "Domain Name: EXAMPLE.COM\nRegistrar: Example\n"),
        None
    );
}

#[tokio::test]
async fn does_not_query_whois_for_tlds_that_omit_expiration_dates() {
    let transport = FakeWhois::new("");
    let client = WhoisClient::new(transport.clone());

    assert_eq!(client.expiration_date("example.de", Duration::from_secs(1)).await, None);
    assert!(transport.queries.lock().unwrap().is_empty());
}

#[tokio::test]
async fn queries_the_seeded_registry_server_for_known_tlds() {
    let transport = FakeWhois::new("Registry Expiry Date: 2030-03-04T00:00:00Z\n");
    let client = WhoisClient::new(transport.clone());

    let expires = client.expiration_date("example.com", Duration::from_secs(1)).await;

    assert_eq!(
        expires.map(|date| date.format("%Y-%m-%d").to_string()).as_deref(),
        Some("2030-03-04")
    );
    assert_eq!(
        transport.queries.lock().unwrap().as_slice(),
        [("whois.verisign-grs.com".to_string(), "example.com".to_string())]
    );
}
