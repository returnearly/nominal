use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::Monitor;

#[model]
pub struct MonitorCondition {
    pub id: Uuid,
    pub monitor_id: Uuid,
    pub expression: String,
    #[default]
    pub sort: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub monitor: BelongsTo<Monitor>,
}
