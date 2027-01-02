use laravel::db::Order;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use super::list::{Sort, both, search};
use super::monitor_choices;
use crate::models::{CheckResult, ConditionResult, Monitor};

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
    #[validate(max_length(200))]
    q: Option<String>,
    sort: Option<String>,
    #[validate(one_of(["asc", "desc"]))]
    dir: Option<String>,
}

/// Orders check results newest first unless the list asks otherwise.
pub fn order(filters: &HistoryFilters) -> [Order; 3] {
    let sort = Sort::new(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["checked_at", "monitor", "latency_ms"],
        ("checked_at", true),
    );
    let order = match sort.column {
        "monitor" => {
            let name = || {
                Monitor::query()
                    .filter(Monitor::id.eq(CheckResult::monitor_id))
                    .select_column(Monitor::name)
            };
            (name().asc(), name().desc())
        }
        "latency_ms" => both!(CheckResult::latency_ms),
        _ => both!(CheckResult::checked_at),
    };

    let tiebreak = if sort.column == "checked_at" {
        sort
    } else {
        Sort::new(None, None, &[], ("checked_at", true))
    };

    [
        sort.order(order),
        tiebreak.order(both!(CheckResult::checked_at)),
        tiebreak.order(both!(CheckResult::id)),
    ]
}

pub async fn index(Query(filters): Query<HistoryFilters>) -> laravel::Result<Page> {
    let [primary, newest, tiebreak] = order(&filters);
    let results = CheckResult::query()
        .with((CheckResult::monitor, CheckResult::probe))
        .filter(search(filters.q.as_deref()).map(|q| {
            CheckResult::monitor_id.is_in(
                Monitor::query()
                    .filter(Monitor::name.contains(q))
                    .select_column(Monitor::id),
            )
        }))
        .filter(CheckResult::success.eq_if_some(filters.success.as_deref().map(|success| success == "1")))
        .filter(CheckResult::monitor_id.eq_if_some(filters.monitor_id))
        .order_by(primary)
        .order_by(newest)
        .order_by(tiebreak)
        .simple_paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(CheckRow::new);

    Ok(inertia::render(
        "History/Index",
        props! { results, filters, monitors => monitor_choices().await? },
    ))
}
