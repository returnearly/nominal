use laravel::db::Condition;
use laravel::model::{BelongsToMany, Relation as _, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::Monitor;

#[model]
pub struct MaintenanceWindow {
    pub id: Uuid,
    pub title: String,
    pub message: Option<String>,
    pub starts_at: Timestamp,
    pub ends_at: Option<Timestamp>,
    #[default]
    pub applies_to_all: bool,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(filter = Monitor::deleted_at.is_null())]
    pub monitors: BelongsToMany<Monitor>,
}

impl MaintenanceWindow {
    pub fn active() -> Condition {
        let now = laravel::now().timestamp();

        MaintenanceWindow::cancelled_at.is_null()
            & MaintenanceWindow::starts_at.le(now)
            & (MaintenanceWindow::ends_at.is_null() | MaintenanceWindow::ends_at.gt(now))
    }

    /// Windows that apply to every monitor, or that the given monitor is attached to.
    pub fn covers(monitor_id: Uuid) -> Condition {
        MaintenanceWindow::applies_to_all.eq(true)
            | MaintenanceWindow::monitors.exists_where(Monitor::id.eq(monitor_id))
    }

    pub fn is_active_at(&self, at: Timestamp) -> bool {
        self.cancelled_at.is_none() && self.starts_at <= at && self.ends_at.is_none_or(|ends_at| ends_at > at)
    }

    pub fn is_scheduled_at(&self, at: Timestamp) -> bool {
        self.cancelled_at.is_none() && self.starts_at > at
    }

    pub fn phase(&self) -> &'static str {
        let now = laravel::now().timestamp();

        if self.cancelled_at.is_some() {
            "cancelled"
        } else if self.is_active_at(now) {
            "active"
        } else if self.is_scheduled_at(now) {
            "scheduled"
        } else {
            "ended"
        }
    }
}
