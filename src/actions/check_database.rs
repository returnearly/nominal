use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::{DatabaseTransport, DatabaseUrl, ProbeError, ProbeResult, SocketOutcome};
use crate::conditions::{CheckContext, php};
use crate::enums::MonitorType;
use crate::models::Monitor;

/// Checks MySQL, Redis, and Postgres monitors through their database transports.
#[derive(Clone)]
pub struct CheckDatabase {
    conditions: EvaluateCheckConditions,
    mysql: Arc<dyn DatabaseTransport>,
    redis: Arc<dyn DatabaseTransport>,
    postgres: Arc<dyn DatabaseTransport>,
}

impl CheckDatabase {
    pub fn new(
        conditions: EvaluateCheckConditions,
        mysql: Arc<dyn DatabaseTransport>,
        redis: Arc<dyn DatabaseTransport>,
        postgres: Arc<dyn DatabaseTransport>,
    ) -> Self {
        Self {
            conditions,
            mysql,
            redis,
            postgres,
        }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let outcome = match self.connect(monitor).await {
            Ok(outcome) => outcome,
            Err(error) => SocketOutcome::failed(None, error.to_string(), None),
        };

        let context = CheckContext {
            response_time_ms: outcome.latency_ms,
            ip: outcome.ip.clone(),
            connected: outcome.connected,
            body: CheckContext::decode_body(outcome.body.as_deref()),
            raw_body: outcome.body.clone(),
            ..CheckContext::default()
        };

        super::socket_result(&self.conditions, monitor, expressions, outcome, context).await
    }

    async fn connect(&self, monitor: &Monitor) -> Result<SocketOutcome, ProbeError> {
        let url = DatabaseUrl::parse(&monitor.target, monitor.monitor_type)?;
        let transport = self.transport(monitor.monitor_type)?;
        let command = monitor
            .request_body
            .as_deref()
            .map(php::trim)
            .filter(|command| !command.is_empty());

        Ok(transport
            .connect(
                &url,
                super::timeout(monitor),
                monitor.ip_family,
                monitor.verify_tls,
                command,
                monitor.outbound_proxy_url(),
            )
            .await)
    }

    fn transport(&self, monitor_type: MonitorType) -> Result<&Arc<dyn DatabaseTransport>, ProbeError> {
        match monitor_type {
            MonitorType::Mysql => Ok(&self.mysql),
            MonitorType::Redis => Ok(&self.redis),
            MonitorType::Postgres => Ok(&self.postgres),
            other => Err(ProbeError::new(format!(
                "Monitor type [{}] is not a database check.",
                other.as_str()
            ))),
        }
    }
}
