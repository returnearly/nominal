use std::error::Error as StdError;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, NoProxy, Proxy, Url};

use super::EvaluateCheckConditions;
use crate::checking::dialer::family_allows;
use crate::checking::url_parts::{parse_url, unbracket};
use crate::checking::{ProbeResult, ProxyConfig, TlsCertificateReader, elapsed_ms, strip_os_error};
use crate::checking::{http_client, read_body};
use crate::conditions::CheckContext;
use crate::enums::IpFamily;
use crate::models::Monitor;

const MAX_REDIRECTS: usize = 5;

/// Checks HTTP and GraphQL monitors, exposing status, body, redirect target, and certificate expiry to conditions.
#[derive(Clone)]
pub struct CheckHttp {
    conditions: EvaluateCheckConditions,
    certificates: Arc<dyn TlsCertificateReader>,
    proxy: ProxyConfig,
}

struct HttpResponse {
    status: u16,
    ip: Option<String>,
    raw_body: String,
    redirect_url: String,
}

impl CheckHttp {
    pub fn new(
        conditions: EvaluateCheckConditions,
        certificates: Arc<dyn TlsCertificateReader>,
        proxy: ProxyConfig,
    ) -> Self {
        Self {
            conditions,
            certificates,
            proxy,
        }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let request = async {
            let started = Instant::now();
            let response = self.request(monitor).await;

            (response, elapsed_ms(started))
        };
        let ((response, latency_ms), certificate_expires_at) =
            laravel::task::join!(request, self.certificate_expiry(monitor));

        let (response, error) = match response {
            Ok(response) => (Some(response), None),
            Err(error) => (None, Some(error)),
        };

        let status = response.as_ref().map(|response| i64::from(response.status));
        let ip = response.as_ref().and_then(|response| response.ip.clone());
        let raw_body = response.as_ref().map(|response| response.raw_body.clone());
        let connected = response.is_some();

        let context = CheckContext {
            status,
            response_time_ms: Some(latency_ms),
            ip: ip.clone(),
            connected,
            certificate_expiration_seconds: super::seconds_until(certificate_expires_at),
            body: CheckContext::decode_body(raw_body.as_deref()),
            raw_body: raw_body.clone(),
            redirect_url: response.map(|response| response.redirect_url),
            ..CheckContext::default()
        };

        let evaluation = self.conditions.handle(monitor, expressions, context, error).await;

        ProbeResult {
            success: evaluation.success,
            connected,
            latency_ms: Some(latency_ms),
            http_status: status,
            resolved_ip: ip,
            certificate_expires_at,
            message: evaluation.message,
            condition_results: evaluation.outcomes,
            response_body: raw_body,
            domain_expires_at: evaluation.domain_expires_at,
        }
    }

    async fn request(&self, monitor: &Monitor) -> Result<HttpResponse, String> {
        let client = self.client(monitor).map_err(|error| error_message(&error))?;
        let method = monitor.method.map_or("GET", |method| method.as_str());
        let method = Method::from_bytes(method.as_bytes()).map_err(|error| error.to_string())?;

        let mut request = client.request(method, &monitor.target);

        for (name, value) in request_headers(monitor) {
            request = request.header(name, value);
        }

        if let Some(body) = request_body(monitor) {
            request = request.body(body);
        }

        let response = request.send().await.map_err(|error| error_message(&error))?;
        let status = response.status().as_u16();
        let ip = response.remote_addr().map(|address| address.ip().to_string());
        let effective = effective_url(monitor, response.url());
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .map(|location| String::from_utf8_lossy(location.as_bytes()).into_owned())
            .filter(|location| !location.is_empty());
        let redirect_url = match location {
            Some(location) => absolute_url(&location, response.url()),
            None => effective,
        };
        let bytes = read_body(response).await.map_err(|error| error_message(&error))?;

        Ok(HttpResponse {
            status,
            ip,
            raw_body: String::from_utf8_lossy(&bytes).into_owned(),
            redirect_url,
        })
    }

    fn client(&self, monitor: &Monitor) -> reqwest::Result<Client> {
        let timeout = super::timeout(monitor);
        let mut builder = http_client(monitor.verify_tls)
            .timeout(timeout)
            .connect_timeout(timeout)
            .redirect(if monitor.follow_redirects {
                Policy::limited(MAX_REDIRECTS)
            } else {
                Policy::none()
            })
            .no_proxy();

        if monitor.ip_family != IpFamily::Any {
            builder = builder.dns_resolver(FamilyResolver(monitor.ip_family));
        }

        for proxy in self.proxies(monitor)? {
            builder = builder.proxy(proxy);
        }

        builder.build()
    }

    /// The monitor's own proxy, else the environment proxies like `ProxyUrl::guzzleFromConfig()`.
    fn proxies(&self, monitor: &Monitor) -> reqwest::Result<Vec<Proxy>> {
        if let Some(url) = monitor.outbound_proxy_url() {
            return Ok(vec![Proxy::all(url)?]);
        }

        let no_proxy = || NoProxy::from_string(&self.proxy.no.join(","));
        let (http, https) = self.proxy.resolved();
        let mut proxies = Vec::new();

        if let Some(http) = http {
            proxies.push(Proxy::http(http)?.no_proxy(no_proxy()));
        }

        if let Some(https) = https {
            proxies.push(Proxy::https(https)?.no_proxy(no_proxy()));
        }

        Ok(proxies)
    }

    async fn certificate_expiry(&self, monitor: &Monitor) -> Option<laravel::time::Timestamp> {
        let parts = parse_url(&monitor.target)?;

        if parts.scheme.as_deref() != Some("https") {
            return None;
        }

        let host = parts.host.filter(|host| !host.is_empty())?;
        let port = parts.port.map_or(Some(443), |port| u16::try_from(port).ok())?;

        self.certificates
            .expires_at(
                unbracket(&host),
                port,
                super::timeout(monitor),
                monitor.outbound_proxy_url(),
            )
            .await
    }
}

fn request_headers(monitor: &Monitor) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = monitor.outbound_request_headers().into_iter().collect();

    if monitor.monitor_type.wraps_graphql_body()
        && !headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("Content-Type"))
    {
        headers.push(("Content-Type".to_string(), "application/json".to_string()));
    }

    headers
}

fn request_body(monitor: &Monitor) -> Option<String> {
    if monitor.monitor_type.wraps_graphql_body() {
        let query = monitor.request_body.clone().unwrap_or_default();

        return Some(serde_json::json!({ "query": query }).to_string());
    }

    monitor.request_body.clone().filter(|body| !body.is_empty())
}

/// Guzzle reports the effective URI as the request was written, so keep the monitor's own spelling when no redirect happened.
fn effective_url(monitor: &Monitor, final_url: &Url) -> String {
    match Url::parse(&monitor.target) {
        Ok(original) if original == *final_url => monitor.target.clone(),
        _ => final_url.to_string(),
    }
}

fn absolute_url(location: &str, base: &Url) -> String {
    base.join(location)
        .map_or_else(|_| location.to_string(), |url| url.to_string())
}

/// Flatten reqwest's error chain into one line, since its top-level message rarely says what went wrong.
fn error_message(error: &reqwest::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();

    while let Some(cause) = source {
        let cause_message = cause.to_string();

        if !message.contains(&cause_message) {
            message = format!("{message}: {cause_message}");
        }

        source = cause.source();
    }

    if error.is_timeout() && !message.contains("timed out") {
        message = format!("{message}: operation timed out");
    }

    strip_os_error(&message)
}

/// Resolves hostnames to the monitor's IP family only, like cURL's `CURLOPT_IPRESOLVE`.
struct FamilyResolver(IpFamily);

impl Resolve for FamilyResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let family = self.0;

        Box::pin(async move {
            let host = name.as_str().to_string();
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|address| family_allows(family, address.ip()))
                .collect();

            if addresses.is_empty() {
                let error: Box<dyn StdError + Send + Sync> =
                    format!("Could not resolve host: {host} ({})", family.as_str()).into();

                return Err(error);
            }

            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}
