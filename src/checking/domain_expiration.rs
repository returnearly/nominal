use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use super::cache;
use async_trait::async_trait;
use chrono::{DateTime, FixedOffset};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::url_parts::{has_scheme, is_ip, parse_url, unbracket};
use super::whois::parse_free_form;
use super::{WhoisClient, now};

const BOOTSTRAP_URL: &str = "https://data.iana.org/rdap/dns.json";
const BOOTSTRAP_KEY: &str = "nominal:rdap:bootstrap";
const REFRESH_WITHIN_SECONDS: i64 = 86400;
const LONG_TTL_SECONDS: i64 = 864000;
const SHORT_TTL_SECONDS: i64 = 259200;
const LONG_REMAINING_SECONDS: i64 = 2592000;

/// Extracts the registrable hostname from a monitor target, or `None` for IPs and single-label hosts.
pub struct DomainHostname;

impl DomainHostname {
    pub fn from_target(target: &str) -> Option<String> {
        let target = target.trim();

        if target.is_empty() {
            return None;
        }

        let lowered = target.to_ascii_lowercase();
        let target = ["icmp://", "ping://"]
            .iter()
            .find(|prefix| lowered.starts_with(*prefix))
            .map_or(target, |prefix| &target[prefix.len()..]);

        if has_scheme(target) {
            return normalize(parse_url(target)?.host.as_deref()?);
        }

        if let Some(rest) = target.strip_prefix('[') {
            let end = rest.find(']').filter(|end| *end > 0)?;

            return normalize(&rest[..end]);
        }

        if target.matches(':').count() == 1 {
            return normalize(target.split(':').next()?);
        }

        normalize(target)
    }
}

fn normalize(host: &str) -> Option<String> {
    if host.is_empty() {
        return None;
    }

    let host = host.trim_end_matches('.').to_lowercase();
    let host = unbracket(&host);

    if is_ip(host) || !host.contains('.') {
        return None;
    }

    Some(host.to_string())
}

#[async_trait]
pub trait DomainExpirationReader: Send + Sync {
    async fn expires_at(&self, hostname: &str, timeout: Duration) -> Option<Timestamp>;
}

/// Fetches JSON documents for RDAP lookups.
#[async_trait]
pub trait JsonClient: Send + Sync {
    async fn get_json(&self, url: &str, timeout: Duration) -> Option<Value>;
}

#[derive(Clone, Debug)]
pub struct ReqwestJsonClient {
    client: reqwest::Client,
}

impl Default for ReqwestJsonClient {
    fn default() -> Self {
        Self {
            client: super::http_client(true)
                .build()
                .expect("the HTTP client configuration is valid"),
        }
    }
}

#[async_trait]
impl JsonClient for ReqwestJsonClient {
    async fn get_json(&self, url: &str, timeout: Duration) -> Option<Value> {
        let response = self
            .client
            .get(url)
            .timeout(timeout)
            .header("Accept", "application/rdap+json, application/json")
            .header("User-Agent", "Nominal/1.0")
            .send()
            .await
            .ok()?;

        if response.status().as_u16() >= 400 {
            return None;
        }

        serde_json::from_slice::<Value>(&super::read_body(response).await.ok()?)
            .ok()
            .filter(|decoded| decoded.is_object() || decoded.is_array())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedExpiration {
    expires_at: String,
    cached_until: String,
}

/// Reads a domain's expiration from RDAP, falling back to WHOIS, and caches the answer for days.
#[derive(Clone)]
pub struct RdapThenWhoisDomainExpirationReader {
    whois: WhoisClient,
    http: Arc<dyn JsonClient>,
}

impl Default for RdapThenWhoisDomainExpirationReader {
    fn default() -> Self {
        Self::new(WhoisClient::default(), Arc::new(ReqwestJsonClient::default()))
    }
}

#[async_trait]
impl DomainExpirationReader for RdapThenWhoisDomainExpirationReader {
    async fn expires_at(&self, hostname: &str, timeout: Duration) -> Option<Timestamp> {
        let hostname = DomainHostname::from_target(hostname)?;
        let cached = cached(&hostname).await;

        if let Some((expires_at, cached_until)) = cached
            && !should_refresh(expires_at, cached_until)
        {
            return Some(expires_at);
        }

        let looked_up = match self.rdap(&hostname, timeout).await {
            Some(expires_at) => Some(expires_at),
            None => self
                .whois
                .expiration_date(&hostname, timeout)
                .await
                .and_then(|date| timestamp(&date)),
        };

        let expires_at = looked_up.or(cached.map(|(expires_at, _)| expires_at));

        if let Some(expires_at) = expires_at {
            remember(&hostname, expires_at).await;
        }

        expires_at
    }
}

impl RdapThenWhoisDomainExpirationReader {
    pub fn new(whois: WhoisClient, http: Arc<dyn JsonClient>) -> Self {
        Self { whois, http }
    }

    async fn rdap(&self, hostname: &str, timeout: Duration) -> Option<Timestamp> {
        let base = self.rdap_base(hostname, timeout).await?;
        let url = format!("{}/domain/{hostname}", base.trim_end_matches('/'));
        let payload = self.http.get_json(&url, timeout).await?;

        payload.get("events")?.as_array()?.iter().find_map(|event| {
            let action = event.get("eventAction").and_then(Value::as_str).unwrap_or_default();
            let date = event
                .get("eventDate")
                .and_then(Value::as_str)
                .filter(|date| !date.is_empty())?;

            if !action.eq_ignore_ascii_case("expiration") {
                return None;
            }

            parse_free_form(date)
                .and_then(|date| timestamp(&date))
                .filter(|expires_at| expires_at.as_second() > 0)
        })
    }

    async fn rdap_base(&self, hostname: &str, timeout: Duration) -> Option<String> {
        let bootstrap = self.bootstrap(timeout).await;
        let labels: Vec<&str> = hostname.split('.').collect();
        let mut best: Option<(usize, &String)> = None;

        for (tld, urls) in &bootstrap {
            let length = tld.matches('.').count() + 1;

            if best.is_some_and(|(best_length, _)| length <= best_length) || length > labels.len() {
                continue;
            }

            let suffix = labels[labels.len() - length..].join(".");

            if suffix.eq_ignore_ascii_case(tld)
                && let Some(url) = urls.first()
            {
                best = Some((length, url));
            }
        }

        best.map(|(_, url)| url.clone()).filter(|url| !url.is_empty())
    }

    async fn bootstrap(&self, timeout: Duration) -> BTreeMap<String, Vec<String>> {
        if let Some(cached) = cache::get::<BTreeMap<String, Vec<String>>>(BOOTSTRAP_KEY).await
            && !cached.is_empty()
        {
            return cached;
        }

        let payload = self.http.get_json(BOOTSTRAP_URL, timeout).await;
        let services = payload
            .as_ref()
            .and_then(|payload| payload.get("services"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut map = BTreeMap::new();

        for service in &services {
            let (Some(tlds), Some(urls)) = (
                service.get(0).and_then(Value::as_array),
                service.get(1).and_then(Value::as_array),
            ) else {
                continue;
            };

            let urls: Vec<String> = urls
                .iter()
                .filter_map(Value::as_str)
                .filter(|url| !url.is_empty())
                .map(String::from)
                .collect();

            if urls.is_empty() {
                continue;
            }

            for tld in tlds.iter().filter_map(Value::as_str).filter(|tld| !tld.is_empty()) {
                map.insert(tld.to_lowercase(), urls.clone());
            }
        }

        if !map.is_empty() {
            cache::put(BOOTSTRAP_KEY, &map, Duration::from_secs(86400)).await;
        }

        map
    }
}

fn cache_key(hostname: &str) -> String {
    format!("nominal:domain-expiration:{hostname}")
}

async fn cached(hostname: &str) -> Option<(Timestamp, Timestamp)> {
    let payload = cache::get::<CachedExpiration>(&cache_key(hostname)).await?;

    Some((payload.expires_at.parse().ok()?, payload.cached_until.parse().ok()?))
}

fn should_refresh(expires_at: Timestamp, cached_until: Timestamp) -> bool {
    let now = now().as_second();

    cached_until.as_second() - now <= REFRESH_WITHIN_SECONDS || expires_at.as_second() - now <= REFRESH_WITHIN_SECONDS
}

async fn remember(hostname: &str, expires_at: Timestamp) {
    let now = now();
    let ttl = if expires_at.as_second() - now.as_second() > LONG_REMAINING_SECONDS {
        LONG_TTL_SECONDS
    } else {
        SHORT_TTL_SECONDS
    };

    let Ok(cached_until) = Timestamp::from_second(now.as_second() + ttl) else {
        return;
    };

    let payload = CachedExpiration {
        expires_at: expires_at.to_string(),
        cached_until: cached_until.to_string(),
    };

    cache::put(&cache_key(hostname), payload, Duration::from_secs(ttl as u64)).await;
}

fn timestamp(date: &DateTime<FixedOffset>) -> Option<Timestamp> {
    Timestamp::new(date.timestamp(), date.timestamp_subsec_nanos() as i32).ok()
}
