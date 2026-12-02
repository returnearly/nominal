use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::enums::AggregateGranularity;
use crate::models::{Monitor, Probe};

#[model]
pub struct CheckAggregate {
    pub id: Uuid,
    pub monitor_id: Uuid,
    pub probe_id: Option<Uuid>,
    pub period_start: Timestamp,
    pub granularity: AggregateGranularity,
    #[default]
    pub up_count: i32,
    #[default]
    pub down_count: i32,
    pub avg_latency_ms: Option<i32>,

    #[belongs_to]
    pub monitor: BelongsTo<Monitor>,
    #[belongs_to]
    pub probe: BelongsTo<Option<Probe>>,
}
