use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::http::handlers::admin::require_admin;
use crate::models::{CheckResult, Monitor, User};

#[laravel::query]
pub struct HistoryFilters {
    success: Option<String>,
    monitor_id: Option<String>,
}

pub async fn index(auth: Auth<User>, Query(filters): Query<HistoryFilters>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;

    let mut query = CheckResult::query().order_by(CheckResult::checked_at.desc()).limit(100);

    if let Some(success) = filters.success.as_deref() {
        match success {
            "1" => query = query.filter(CheckResult::success.eq(true)),
            "0" => query = query.filter(CheckResult::success.eq(false)),
            _ => {}
        }
    }

    if let Some(monitor_id) = filters.monitor_id.as_deref() {
        if let Ok(id) = monitor_id.parse::<Uuid>() {
            query = query.filter(CheckResult::monitor_id.eq(id));
        }
    }

    let rows = query.get().await?;
    let monitor_ids: Vec<Uuid> = rows.iter().map(|row| row.monitor_id).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let monitors = if monitor_ids.is_empty() {
        Vec::new()
    } else {
        Monitor::query()
            .filter(Monitor::id.is_in(monitor_ids))
            .get()
            .await?
    };
    let names: std::collections::HashMap<Uuid, String> = monitors
        .into_iter()
        .map(|monitor| (monitor.id, monitor.name))
        .collect();

    let results: Vec<_> = rows
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "id": row.id,
                "monitor_id": row.monitor_id,
                "monitor_name": names.get(&row.monitor_id).cloned().unwrap_or_else(|| "Unknown".into()),
                "success": row.success,
                "latency_ms": row.latency_ms,
                "http_status": row.http_status,
                "resolved_ip": row.resolved_ip,
                "message": row.message,
                "checked_at": row.checked_at.to_string(),
            })
        })
        .collect();

    Ok(inertia::render(
        "History/Index",
        props! {
            results,
            filters => serde_json::json!({
                "success": filters.success,
                "monitor_id": filters.monitor_id,
            }),
        },
    ))
}
