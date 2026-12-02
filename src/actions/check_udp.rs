use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::{ProbeResult, SocketAddress, SocketOutcome, UdpTransport};
use crate::models::Monitor;

#[derive(Clone)]
pub struct CheckUdp {
    conditions: EvaluateCheckConditions,
    transport: Arc<dyn UdpTransport>,
}

impl CheckUdp {
    pub fn new(conditions: EvaluateCheckConditions, transport: Arc<dyn UdpTransport>) -> Self {
        Self { conditions, transport }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let outcome = match SocketAddress::parse(&monitor.target, None) {
            Ok(address) => {
                self.transport
                    .connect(
                        &address.host,
                        address.port,
                        super::timeout(monitor),
                        monitor.ip_family,
                        monitor.request_body.as_deref(),
                    )
                    .await
            }
            Err(error) => SocketOutcome::failed(None, error.to_string(), None),
        };

        let context = super::socket_context(&outcome);

        super::socket_result(&self.conditions, monitor, expressions, outcome, context).await
    }
}
