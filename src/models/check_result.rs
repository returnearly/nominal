use laravel::db::Json;
use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Monitor, Probe};

#[model]
pub struct CheckResult {
    pub id: Uuid,
    pub monitor_id: Uuid,
    pub probe_id: Option<Uuid>,
    pub checked_at: Timestamp,
    pub success: bool,
    pub latency_ms: Option<i32>,
    pub http_status: Option<i32>,
    pub resolved_ip: Option<String>,
    pub certificate_expires_at: Option<Timestamp>,
    pub domain_expires_at: Option<Timestamp>,
    pub message: Option<String>,
    pub condition_results: Option<Json<Vec<ConditionResult>>>,

    #[belongs_to]
    pub monitor: BelongsTo<Monitor>,
    #[belongs_to]
    pub probe: BelongsTo<Option<Probe>>,
}

/// One evaluated condition expression, stored in the same shape as PHP's `ConditionOutcome::toArray`...
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConditionResult {
    pub expression: String,
    pub passed: bool,
    pub actual: serde_json::Value,
}

impl CheckResult {
    pub fn condition_result_list(&self) -> &[ConditionResult] {
        self.condition_results.as_deref().map_or(&[], Vec::as_slice)
    }
}
