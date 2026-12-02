use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Monitor, StatusPage};

/// A monitor listed on a status page, with its public name and position...
#[model(table = "status_page_monitor")]
pub struct StatusPageMonitor {
    pub id: Uuid,
    pub status_page_id: Uuid,
    pub monitor_id: Uuid,
    pub public_name: Option<String>,
    #[default]
    pub sort: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub status_page: BelongsTo<StatusPage>,
    #[belongs_to]
    pub monitor: BelongsTo<Monitor>,
}
