use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::url_parts::parse_url;
use crate::checking::{ProbeResult, SocketAddress, SocketOutcome, WebSocketRequest, WebSocketTransport};
use crate::models::Monitor;

#[derive(Clone)]
pub struct CheckWebSocket {
    conditions: EvaluateCheckConditions,
    transport: Arc<dyn WebSocketTransport>,
}

impl CheckWebSocket {
    pub fn new(conditions: EvaluateCheckConditions, transport: Arc<dyn WebSocketTransport>) -> Self {
        Self { conditions, transport }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let secure = is_secure(&monitor.target);

        let outcome = match SocketAddress::parse(&monitor.target, Some(if secure { 443 } else { 80 })) {
            Ok(address) => {
                let request = WebSocketRequest {
                    path: if address.path.is_empty() {
                        "/".to_string()
                    } else {
                        address.path
                    },
                    host: address.host,
                    port: address.port,
                    secure,
                    timeout: super::timeout(monitor),
                    family: monitor.ip_family,
                    verify_tls: monitor.verify_tls,
                    headers: monitor.outbound_request_headers(),
                    body: monitor.request_body.clone(),
                    proxy_url: monitor.outbound_proxy_url().map(String::from),
                };

                self.transport.connect(&request).await
            }
            Err(error) => SocketOutcome::failed(None, error.to_string(), None),
        };

        let context = super::socket_context(&outcome);

        super::socket_result(&self.conditions, monitor, expressions, outcome, context).await
    }
}

fn is_secure(target: &str) -> bool {
    let scheme = parse_url(target)
        .and_then(|parts| parts.scheme)
        .unwrap_or_default()
        .to_ascii_lowercase();

    matches!(scheme.as_str(), "wss" | "https" | "ssl")
}
