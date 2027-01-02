use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::{ProbeResult, SocketAddress, SocketOutcome, TlsTransport};
use crate::models::Monitor;

#[derive(Clone)]
pub struct CheckTls {
    conditions: EvaluateCheckConditions,
    transport: Arc<dyn TlsTransport>,
}

impl CheckTls {
    pub fn new(conditions: EvaluateCheckConditions, transport: Arc<dyn TlsTransport>) -> Self {
        Self { conditions, transport }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let outcome = match SocketAddress::parse(&monitor.target, Some(monitor.starttls.default_port())) {
            Ok(address) => {
                self.transport
                    .connect_with_starttls(
                        &address.host,
                        address.port,
                        super::timeout(monitor),
                        monitor.ip_family,
                        monitor.verify_tls,
                        monitor.request_body.as_deref(),
                        monitor.outbound_proxy_url(),
                        monitor.starttls.for_port(address.port),
                    )
                    .await
            }
            Err(error) => SocketOutcome::failed(None, error.to_string(), None),
        };

        let mut context = super::socket_context(&outcome);
        context.certificate_expiration_seconds = super::seconds_until(outcome.certificate_expires_at);

        super::socket_result(&self.conditions, monitor, expressions, outcome, context).await
    }
}
