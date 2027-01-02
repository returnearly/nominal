use laravel::db::Condition;
use laravel::model::{BelongsToMany, HasMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{CheckResult, Monitor};

#[model]
pub struct Probe {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub queue: String,
    #[default]
    pub enabled: bool,
    #[default]
    pub is_default: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(filter = Monitor::deleted_at.is_null())]
    pub monitors: BelongsToMany<Monitor>,
    #[has_many]
    pub check_results: HasMany<CheckResult>,
}

impl Probe {
    pub fn defaults() -> Condition {
        Probe::is_default.eq(true) & Probe::enabled.eq(true)
    }
}
