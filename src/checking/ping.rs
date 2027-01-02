use std::net::IpAddr;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use regex::Regex;
use surge_ping::{Client, Config, ICMP, PingIdentifier, PingSequence};

use super::dialer::{connect_tcp, family_allows};
use super::url_parts::unbracket;
use super::{PingOutcome, elapsed_ms, io_message};
use crate::enums::IpFamily;

const FALLBACK_PORTS: [u16; 2] = [443, 80];

static ROUND_TRIP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)time[=<]\s*([\d.]+)\s*ms").expect("valid regex"));
static PARENTHESIZED_IP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\((\d{1,3}(?:\.\d{1,3}){3}|[0-9a-f:]+)\)").expect("valid regex"));
static FROM_IP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)from\s+(\d{1,3}(?:\.\d{1,3}){3}|[0-9a-f:]+)").expect("valid regex"));

#[async_trait]
pub trait PingTransport: Send + Sync {
    async fn ping(&self, host: &str, timeout: Duration, family: IpFamily) -> PingOutcome;
}

/// Pings over ICMP (surge-ping, or the system `ping` when ICMP sockets aren't permitted), falling back to a TCP
/// connect on ports 443 and 80 for hosts that drop ICMP.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcmpThenTcpPingTransport;

#[async_trait]
impl PingTransport for IcmpThenTcpPingTransport {
    async fn ping(&self, host: &str, timeout: Duration, family: IpFamily) -> PingOutcome {
        let host = normalize(host);
        let icmp = icmp(host, timeout, family).await;

        if icmp.connected {
            return icmp;
        }

        tcp(host, timeout, family, icmp.message).await
    }
}

fn normalize(target: &str) -> &str {
    let target = target.trim();
    let lowered = target.to_ascii_lowercase();
    let target = ["icmp://", "ping://"]
        .iter()
        .find(|prefix| lowered.starts_with(*prefix))
        .map_or(target, |prefix| &target[prefix.len()..]);

    unbracket(target.trim_end_matches('/'))
}

async fn icmp(host: &str, timeout: Duration, family: IpFamily) -> PingOutcome {
    let ip = match resolve_ip(host, family).await {
        Ok(ip) => ip,
        Err(message) => return failed(None, None, message),
    };

    let config = match ip {
        IpAddr::V4(_) => Config::default(),
        IpAddr::V6(_) => Config::builder().kind(ICMP::V6).build(),
    };

    let Ok(client) = Client::new(&config) else {
        return system_ping(host, timeout, family).await;
    };

    let started = Instant::now();
    let mut pinger = client.pinger(ip, PingIdentifier(rand::random())).await;
    pinger.timeout(timeout);

    match pinger.ping(PingSequence(0), &[0; 56]).await {
        Ok((_, round_trip)) => PingOutcome {
            connected: true,
            latency_ms: Some((round_trip.as_secs_f64() * 1000.0).round() as i64),
            ip: Some(ip.to_string()),
            message: None,
        },
        Err(error) => failed(Some(elapsed_ms(started)), Some(ip.to_string()), error.to_string()),
    }
}

async fn resolve_ip(host: &str, family: IpFamily) -> Result<IpAddr, String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(ip);
    }

    tokio::net::lookup_host((host, 0))
        .await
        .map_err(|error| format!("Could not resolve host {host}: {}", io_message(&error)))?
        .map(|address| address.ip())
        .find(|ip| family_allows(family, *ip))
        .ok_or_else(|| format!("Could not resolve host {host} to an {} address", family.as_str()))
}

/// Run the system `ping` binary, which is setuid or capability-enabled where unprivileged ICMP sockets aren't.
async fn system_ping(host: &str, timeout: Duration, family: IpFamily) -> PingOutcome {
    let seconds = timeout.as_secs().max(1);
    let mut command = tokio::process::Command::new("ping");

    if cfg!(target_os = "macos") {
        if family == IpFamily::Ipv6 {
            command = tokio::process::Command::new("ping6");
        }
        command.args(["-c", "1", "-W", &(seconds * 1000).to_string()]);
    } else {
        match family {
            IpFamily::Ipv4 => command.arg("-4"),
            IpFamily::Ipv6 => command.arg("-6"),
            IpFamily::Any => &mut command,
        };
        command.args(["-c", "1", "-W", &seconds.to_string()]);
    }

    command.arg(host).kill_on_drop(true);

    let started = Instant::now();

    let output = match tokio::time::timeout(timeout + Duration::from_secs(2), command.output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(error)) => return failed(None, None, io_message(&error)),
        Err(_) => return failed(None, None, "ICMP ping timed out"),
    };

    let latency_ms = elapsed_ms(started);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    let ip = extract_ip(&combined);

    if !output.status.success() {
        let message = match stderr.trim() {
            "" => "ICMP ping failed".to_string(),
            message => message.to_string(),
        };

        return failed(Some(latency_ms), ip, message);
    }

    let latency_ms = ROUND_TRIP
        .captures(&combined)
        .and_then(|captures| captures[1].parse::<f64>().ok())
        .map_or(latency_ms, |milliseconds| milliseconds.round() as i64);

    PingOutcome {
        connected: true,
        latency_ms: Some(latency_ms),
        ip,
        message: None,
    }
}

fn extract_ip(output: &str) -> Option<String> {
    PARENTHESIZED_IP
        .captures(output)
        .or_else(|| FROM_IP.captures(output))
        .map(|captures| captures[1].to_string())
}

async fn tcp(host: &str, timeout: Duration, family: IpFamily, icmp_error: Option<String>) -> PingOutcome {
    let mut last_error = icmp_error.unwrap_or_else(|| "TCP fallback failed".into());

    for port in FALLBACK_PORTS {
        let started = Instant::now();

        match tokio::time::timeout(timeout, connect_tcp(host, port, family)).await {
            Ok(Ok(stream)) => {
                return PingOutcome {
                    connected: true,
                    latency_ms: Some(elapsed_ms(started)),
                    ip: stream.peer_addr().ok().map(|address| address.ip().to_string()),
                    message: None,
                };
            }
            Ok(Err(error)) => last_error = error.0,
            Err(_) => last_error = "Connection timed out".into(),
        }
    }

    failed(None, None, last_error)
}

fn failed(latency_ms: Option<i64>, ip: Option<String>, message: impl Into<String>) -> PingOutcome {
    PingOutcome {
        connected: false,
        latency_ms,
        ip,
        message: Some(message.into()),
    }
}
