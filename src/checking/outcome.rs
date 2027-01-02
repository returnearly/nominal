use laravel::time::Timestamp;

use crate::conditions::ConditionOutcome;
use crate::models::ConditionResult;

/// What a TCP, UDP, TLS, WebSocket, or database transport observed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SocketOutcome {
    pub connected: bool,
    pub latency_ms: Option<i64>,
    pub ip: Option<String>,
    pub message: Option<String>,
    pub body: Option<String>,
    pub certificate_expires_at: Option<Timestamp>,
}

impl SocketOutcome {
    pub fn ok(latency_ms: i64, ip: Option<String>, body: Option<String>) -> Self {
        Self {
            connected: true,
            latency_ms: Some(latency_ms),
            ip,
            body,
            ..Self::default()
        }
    }

    pub fn failed(latency_ms: Option<i64>, message: impl Into<String>, ip: Option<String>) -> Self {
        Self {
            latency_ms,
            ip,
            message: Some(message.into()),
            ..Self::default()
        }
    }

    pub fn with_certificate_expiry(mut self, expires_at: Option<Timestamp>) -> Self {
        self.certificate_expires_at = expires_at;
        self
    }
}

/// What a DNS query observed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DnsOutcome {
    pub connected: bool,
    pub latency_ms: Option<i64>,
    pub ip: Option<String>,
    pub rcode: Option<String>,
    pub answers: Vec<String>,
    pub message: Option<String>,
}

impl DnsOutcome {
    pub fn ok(latency_ms: i64, ip: Option<String>, rcode: impl Into<String>, answers: Vec<String>) -> Self {
        Self {
            connected: true,
            latency_ms: Some(latency_ms),
            ip,
            rcode: Some(rcode.into()),
            answers,
            message: None,
        }
    }

    pub fn failed(latency_ms: Option<i64>, message: impl Into<String>, ip: Option<String>) -> Self {
        Self {
            latency_ms,
            ip,
            message: Some(message.into()),
            ..Self::default()
        }
    }

    /// The first answer, exposed to conditions as `[BODY]`.
    pub fn body(&self) -> Option<String> {
        self.answers.first().cloned()
    }
}

/// What a ping observed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PingOutcome {
    pub connected: bool,
    pub latency_ms: Option<i64>,
    pub ip: Option<String>,
    pub message: Option<String>,
}

/// The result of checking a monitor once, in the shape `RecordCheckResult` stores.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProbeResult {
    pub success: bool,
    pub connected: bool,
    pub latency_ms: Option<i64>,
    pub http_status: Option<i64>,
    pub resolved_ip: Option<String>,
    pub certificate_expires_at: Option<Timestamp>,
    pub message: Option<String>,
    pub condition_results: Vec<ConditionOutcome>,
    pub response_body: Option<String>,
    pub domain_expires_at: Option<Timestamp>,
}

impl ProbeResult {
    /// Condition outcomes in the JSON shape stored on `check_results.condition_results`.
    pub fn condition_result_list(&self) -> Vec<ConditionResult> {
        self.condition_results.iter().map(ConditionOutcome::to_result).collect()
    }
}
