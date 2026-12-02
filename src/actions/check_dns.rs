use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::{DnsOutcome, DnsTransport, ProbeResult};
use crate::conditions::{CheckContext, php};
use crate::enums::DnsQueryType;
use crate::models::Monitor;

#[derive(Clone)]
pub struct CheckDns {
    conditions: EvaluateCheckConditions,
    transport: Arc<dyn DnsTransport>,
}

impl CheckDns {
    pub fn new(conditions: EvaluateCheckConditions, transport: Arc<dyn DnsTransport>) -> Self {
        Self { conditions, transport }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let name = php::trim(monitor.dns_query_name.as_deref().unwrap_or_default());
        let query_type = monitor.dns_query_type.unwrap_or(DnsQueryType::A);

        let outcome = if name.is_empty() {
            DnsOutcome::failed(None, "DNS query name is required.", None)
        } else {
            self.transport
                .query(
                    &monitor.target,
                    name,
                    query_type,
                    super::timeout(monitor),
                    monitor.ip_family,
                )
                .await
        };

        let body = outcome.body();
        let context = CheckContext {
            response_time_ms: outcome.latency_ms,
            ip: outcome.ip.clone(),
            connected: outcome.connected,
            body: body.clone().map_or(serde_json::Value::Null, serde_json::Value::String),
            raw_body: body.clone(),
            dns_rcode: outcome.rcode.clone(),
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
            response_body: body,
            ..ProbeResult::default()
        }
    }
}
