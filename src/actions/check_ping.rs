use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::{PingTransport, ProbeResult};
use crate::conditions::CheckContext;
use crate::models::Monitor;

#[derive(Clone)]
pub struct CheckPing {
    conditions: EvaluateCheckConditions,
    transport: Arc<dyn PingTransport>,
}

impl CheckPing {
    pub fn new(conditions: EvaluateCheckConditions, transport: Arc<dyn PingTransport>) -> Self {
        Self { conditions, transport }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let outcome = self
            .transport
            .ping(&monitor.target, super::timeout(monitor), monitor.ip_family)
            .await;

        let context = CheckContext {
            response_time_ms: outcome.latency_ms,
            ip: outcome.ip.clone(),
            connected: outcome.connected,
            ..CheckContext::default()
        };

        let error = if outcome.connected {
            None
        } else {
            outcome.message.clone()
        };
        let evaluation = self.conditions.handle(monitor, expressions, context, error).await;

        ProbeResult {
            success: evaluation.success,
            connected: outcome.connected,
            latency_ms: outcome.latency_ms,
            resolved_ip: outcome.ip,
            message: evaluation.message,
            condition_results: evaluation.outcomes,
            domain_expires_at: evaluation.domain_expires_at,
            ..ProbeResult::default()
        }
    }
}
