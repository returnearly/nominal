use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use super::monitor_choices;
use crate::models::{CheckResult, ConditionResult};

pub const PER_PAGE: u64 = 50;

#[derive(Serialize)]
pub struct CheckRow {
    id: Uuid,
    monitor_id: Uuid,
    monitor_name: String,
    monitor_deleted: bool,
    probe: Option<String>,
    success: bool,
    latency_ms: Option<i32>,
    http_status: Option<i32>,
    resolved_ip: Option<String>,
    message: Option<String>,
    checked_at: Timestamp,
    conditions: Vec<ConditionResult>,
}

impl CheckRow {
    /// Needs `monitor` and `probe` loaded.
    pub fn new(row: CheckResult) -> Self {
        Self {
            id: row.id,
            monitor_id: row.monitor_id,
            monitor_name: row.monitor.name.clone(),
            monitor_deleted: row.monitor.is_trashed(),
            probe: row.probe.as_ref().map(|probe| probe.name.clone()),
            conditions: row.condition_result_list().to_vec(),
            success: row.success,
            latency_ms: row.latency_ms,
            http_status: row.http_status,
            resolved_ip: row.resolved_ip,
            message: row.message,
            checked_at: row.checked_at,
        }
    }
}

#[laravel::query]
#[derive(Serialize)]
pub struct HistoryFilters {
    #[validate(one_of(["1", "0"]))]
    success: Option<String>,
    monitor_id: Option<Uuid>,
}

pub async fn index(Query(filters): Query<HistoryFilters>) -> laravel::Result<Page> {
    let results = CheckResult::query()
        .with((CheckResult::monitor, CheckResult::probe))
        .filter(CheckResult::success.eq_if_some(filters.success.as_deref().map(|success| success == "1")))
        .filter(CheckResult::monitor_id.eq_if_some(filters.monitor_id))
        .order_by(CheckResult::checked_at.desc())
        .order_by(CheckResult::id.desc())
        .simple_paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(CheckRow::new);

    Ok(inertia::render(
        "History/Index",
        props! { results, filters, monitors => monitor_choices().await? },
    ))
}
