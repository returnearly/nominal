use std::time::{Duration, Instant};

use async_trait::async_trait;

use super::socket::connect_udp;
use super::{DnsMessage, DnsOutcome, SocketAddress, elapsed_ms};
use crate::enums::{DnsQueryType, IpFamily};

const RESPONSE_LIMIT: usize = 4096;

#[async_trait]
pub trait DnsTransport: Send + Sync {
    async fn query(
        &self,
        resolver: &str,
        name: &str,
        query_type: DnsQueryType,
        timeout: Duration,
        family: IpFamily,
    ) -> DnsOutcome;
}

/// Sends a single query datagram to the resolver and parses the reply.
#[derive(Clone, Copy, Debug, Default)]
pub struct UdpDnsTransport;

#[async_trait]
impl DnsTransport for UdpDnsTransport {
    async fn query(
        &self,
        resolver: &str,
        name: &str,
        query_type: DnsQueryType,
        timeout: Duration,
        family: IpFamily,
    ) -> DnsOutcome {
        let prepared = SocketAddress::parse(resolver, Some(53))
            .and_then(|address| Ok((address, DnsMessage::query(name, query_type, rand::random())?)));

        let (address, packet) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return DnsOutcome::failed(None, error.0, None),
        };

        let started = Instant::now();

        let socket = match tokio::time::timeout(timeout, connect_udp(&address.host, address.port, family)).await {
            Ok(Ok(socket)) => socket,
            Ok(Err(error)) => return DnsOutcome::failed(Some(elapsed_ms(started)), error.0, None),
            Err(_) => return DnsOutcome::failed(Some(elapsed_ms(started)), "DNS connection failed", None),
        };

        let ip = socket.peer_addr().ok().map(|address| address.ip().to_string());
        let _ = socket.send(&packet).await;
        let mut buffer = vec![0u8; RESPONSE_LIMIT];
        let received = tokio::time::timeout(timeout, socket.recv(&mut buffer)).await;
        let latency_ms = elapsed_ms(started);

        let response = match received {
            Ok(Ok(read)) if read > 0 => &buffer[..read],
            _ => return DnsOutcome::failed(Some(latency_ms), "DNS query timed out", ip),
        };

        match DnsMessage::parse(response) {
            Ok(parsed) => DnsOutcome::ok(latency_ms, ip, parsed.rcode, parsed.answers),
            Err(error) => DnsOutcome::failed(Some(latency_ms), error.0, ip),
        }
    }
}
