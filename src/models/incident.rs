use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, HasMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::enums::{IncidentImpact, IncidentStatus};
// `#[model]` generates an `IncidentUpdate` builder for `Incident`, so the model needs another name here...
use crate::models::IncidentUpdate as IncidentUpdateModel;
use crate::models::{Monitor, StatusPage};

#[model]
pub struct Incident {
    pub id: Uuid,
    pub status_page_id: Uuid,
    pub title: String,
    pub status: IncidentStatus,
    pub impact: IncidentImpact,
    pub started_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub status_page: BelongsTo<StatusPage>,
    #[has_many]
    pub updates: HasMany<IncidentUpdateModel>,
    #[belongs_to_many(filter = Monitor::deleted_at.is_null())]
    pub monitors: BelongsToMany<Monitor>,
}

impl Incident {
    pub fn unresolved() -> Condition {
        Incident::status.ne(IncidentStatus::Resolved) & Incident::resolved_at.is_null()
    }

    pub fn is_resolved(&self) -> bool {
        self.status.is_resolved() || self.resolved_at.is_some()
    }

    pub fn is_active(&self) -> bool {
        if self.is_resolved() {
            return false;
        }

        !(self.status == IncidentStatus::Scheduled && self.started_at > laravel::now().timestamp())
    }

    pub fn is_maintenance(&self) -> bool {
        self.status == IncidentStatus::Scheduled && !self.is_resolved()
    }
}
