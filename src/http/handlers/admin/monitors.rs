use laravel::auth::{Auth, Authenticate};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::{InvalidInput, Sometimes};
use serde::Serialize;

use crate::actions::{
    MonitorInput, compute_monitor_uptime, default_condition_expressions, dispatch_monitor_check,
    load_recent_check_results, normalize_tags, pause_monitor, resume_monitor, save_monitor,
};
use crate::enums::{HttpMethod, IpFamily, MonitorStatus, MonitorType};
use crate::http::handlers::admin::{nominal_config, option_list, require_admin};
use crate::models::{CheckResult, Monitor, MonitorCondition, User};

#[derive(Serialize)]
struct MonitorCard {
    id: Uuid,
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    #[serde(rename = "type")]
    monitor_type: MonitorType,
    target: String,
    status: MonitorStatus,
    enabled: bool,
    interval_seconds: i32,
    last_checked_at: Option<String>,
    consecutive_failures: i32,
    consecutive_successes: i32,
    recent: Vec<RecentCheck>,
    uptime: UptimeProps,
}

#[derive(Serialize)]
struct RecentCheck {
    success: bool,
    latency_ms: Option<i32>,
    checked_at: String,
}

#[derive(Serialize)]
struct UptimeProps {
    one_hour: Option<f64>,
    twenty_four_hours: Option<f64>,
    seven_days: Option<f64>,
    thirty_days: Option<f64>,
    ninety_days: Option<f64>,
}

#[derive(Serialize)]
struct Stats {
    up: i64,
    down: i64,
    maintenance: i64,
    pending: i64,
    paused: i64,
}

#[laravel::query]
pub struct MonitorFilters {
    status: Option<String>,
    #[serde(rename = "type")]
    monitor_type: Option<String>,
    tag: Option<String>,
    q: Option<String>,
}

pub async fn index(auth: Auth<User>, Query(filters): Query<MonitorFilters>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    let api_managed = nominal_config().api_managed;

    let mut query = Monitor::query().filter(Monitor::not_deleted());

    if let Some(status) = filters.status.as_deref().filter(|value| !value.is_empty())
        && let Ok(status) = serde_json::from_value::<MonitorStatus>(serde_json::Value::String(status.into()))
    {
        query = query.filter(Monitor::status.eq(status));
    }
    if let Some(monitor_type) = filters.monitor_type.as_deref().filter(|value| !value.is_empty())
        && let Ok(monitor_type) = serde_json::from_value::<MonitorType>(serde_json::Value::String(monitor_type.into()))
    {
        query = query.filter(Monitor::monitor_type.eq(monitor_type));
    }
    if let Some(tag) = filters.tag.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        query = query.filter(Monitor::tagged(tag));
    }
    if let Some(q) = filters.q.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        query =
            query.filter(Monitor::name.contains(q) | Monitor::target.contains(q) | Monitor::description.contains(q));
    }

    let monitors = query.order_by(Monitor::name.asc()).get().await?;
    let ids: Vec<Uuid> = monitors.iter().map(|monitor| monitor.id).collect();
    let uptimes = compute_monitor_uptime(&ids).await?;
    let recent = load_recent_check_results(&ids, 40).await?;

    let cards: Vec<MonitorCard> = monitors
        .into_iter()
        .map(|monitor| {
            let uptime = uptimes.get(&monitor.id).copied().unwrap_or_default();
            MonitorCard {
                id: monitor.id,
                name: monitor.name.clone(),
                description: monitor.description.clone(),
                tags: monitor.tag_list().to_vec(),
                monitor_type: monitor.monitor_type,
                target: monitor.target.clone(),
                status: monitor.status,
                enabled: monitor.enabled,
                interval_seconds: monitor.interval_seconds,
                last_checked_at: monitor.last_checked_at.map(|at| at.to_string()),
                consecutive_failures: monitor.consecutive_failures,
                consecutive_successes: monitor.consecutive_successes,
                recent: recent
                    .get(&monitor.id)
                    .into_iter()
                    .flatten()
                    .map(|check| RecentCheck {
                        success: check.success,
                        latency_ms: check.latency_ms,
                        checked_at: check.checked_at.to_string(),
                    })
                    .collect(),
                uptime: UptimeProps {
                    one_hour: uptime.one_hour,
                    twenty_four_hours: uptime.twenty_four_hours,
                    seven_days: uptime.seven_days,
                    thirty_days: uptime.thirty_days,
                    ninety_days: uptime.ninety_days,
                },
            }
        })
        .collect();

    let stats = Stats {
        up: Monitor::query()
            .filter(Monitor::not_deleted() & Monitor::status.eq(MonitorStatus::Up))
            .count()
            .await? as i64,
        down: Monitor::query()
            .filter(Monitor::not_deleted() & Monitor::status.eq(MonitorStatus::Down))
            .count()
            .await? as i64,
        maintenance: Monitor::query()
            .filter(Monitor::not_deleted() & Monitor::status.eq(MonitorStatus::Maintenance))
            .count()
            .await? as i64,
        pending: Monitor::query()
            .filter(Monitor::not_deleted() & Monitor::status.eq(MonitorStatus::Pending))
            .count()
            .await? as i64,
        paused: Monitor::query()
            .filter(Monitor::not_deleted() & Monitor::status.eq(MonitorStatus::Paused))
            .count()
            .await? as i64,
    };

    Ok(inertia::render(
        "Monitors/Index",
        props! {
            monitors => cards,
            stats,
            filters => serde_json::json!({
                "status": filters.status,
                "type": filters.monitor_type,
                "tag": filters.tag,
                "q": filters.q,
            }),
            apiManaged => api_managed,
        },
    ))
}

pub async fn show(auth: Auth<User>, monitor: Monitor) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(monitor.is_trashed(), 404)?;

    let uptime = compute_monitor_uptime(&[monitor.id])
        .await?
        .remove(&monitor.id)
        .unwrap_or_default();
    let recent_map = load_recent_check_results(&[monitor.id], 40).await?;
    let recent = recent_map.get(&monitor.id).cloned().unwrap_or_default();
    let history = CheckResult::query()
        .filter(CheckResult::monitor_id.eq(monitor.id))
        .order_by(CheckResult::checked_at.desc())
        .limit(50)
        .get()
        .await?;
    let conditions = monitor.conditions().pluck(MonitorCondition::expression).await?;

    let card = serde_json::json!({
        "id": monitor.id,
        "name": monitor.name,
        "description": monitor.description,
        "tags": monitor.tag_list(),
        "type": monitor.monitor_type,
        "target": monitor.target,
        "status": monitor.status,
        "enabled": monitor.enabled,
        "interval_seconds": monitor.interval_seconds,
        "timeout_seconds": monitor.timeout_seconds,
        "method": monitor.method,
        "follow_redirects": monitor.follow_redirects,
        "verify_tls": monitor.verify_tls,
        "request_body": monitor.request_body,
        "conditions": conditions,
        "last_checked_at": monitor.last_checked_at.map(|at| at.to_string()),
        "consecutive_failures": monitor.consecutive_failures,
        "consecutive_successes": monitor.consecutive_successes,
        "recent": recent.iter().map(|check| serde_json::json!({
            "success": check.success,
            "latency_ms": check.latency_ms,
            "checked_at": check.checked_at.to_string(),
        })).collect::<Vec<_>>(),
        "uptime": {
            "one_hour": uptime.one_hour,
            "twenty_four_hours": uptime.twenty_four_hours,
            "seven_days": uptime.seven_days,
            "thirty_days": uptime.thirty_days,
            "ninety_days": uptime.ninety_days,
        }
    });

    let history_rows: Vec<_> = history
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "id": row.id,
                "monitor_id": row.monitor_id,
                "monitor_name": monitor.name,
                "success": row.success,
                "latency_ms": row.latency_ms,
                "http_status": row.http_status,
                "resolved_ip": row.resolved_ip,
                "message": row.message,
                "checked_at": row.checked_at.to_string(),
            })
        })
        .collect();

    let trend: Vec<_> = recent
        .iter()
        .map(|row| {
            serde_json::json!({
                "checked_at": row.checked_at.to_string(),
                "latency_ms": row.latency_ms,
                "success": row.success,
            })
        })
        .collect();

    Ok(inertia::render(
        "Monitors/Show",
        props! {
            monitor => card,
            history => history_rows,
            trend,
            apiManaged => nominal_config().api_managed,
        },
    ))
}

pub async fn create(auth: Auth<User>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(nominal_config().api_managed, 403)?;

    form_page(None).await
}

pub async fn edit(auth: Auth<User>, monitor: Monitor) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(monitor.is_trashed() || nominal_config().api_managed, 404)?;

    form_page(Some(monitor)).await
}

async fn form_page(monitor: Option<Monitor>) -> laravel::Result<Page> {
    let conditions = match &monitor {
        Some(monitor) => monitor.conditions().pluck(MonitorCondition::expression).await?,
        None => default_condition_expressions(MonitorType::Http),
    };

    let payload = match monitor {
        Some(monitor) => serde_json::json!({
            "id": monitor.id,
            "name": monitor.name,
            "description": monitor.description,
            "tags": monitor.tag_list(),
            "type": monitor.monitor_type,
            "target": monitor.target,
            "method": monitor.method,
            "interval_seconds": monitor.interval_seconds,
            "timeout_seconds": monitor.timeout_seconds,
            "enabled": monitor.enabled,
            "follow_redirects": monitor.follow_redirects,
            "verify_tls": monitor.verify_tls,
            "request_body": monitor.request_body,
            "conditions": conditions,
            "dns_query_name": monitor.dns_query_name,
            "dns_query_type": monitor.dns_query_type,
            "ip_family": monitor.ip_family,
        }),
        None => serde_json::Value::Null,
    };

    Ok(inertia::render(
        "Monitors/Form",
        props! {
            mode => if payload.is_null() { "create" } else { "edit" },
            monitor => payload,
            types => option_list(MonitorType::ALL.into_iter().map(|item| (item.as_str(), item.label()))),
            methods => option_list(HttpMethod::ALL.into_iter().map(|item| (item.as_str(), item.as_str()))),
            defaultConditions => MonitorType::ALL
                .into_iter()
                .map(|item| (item.as_str(), default_condition_expressions(item)))
                .collect::<std::collections::BTreeMap<_, _>>(),
            ipFamilies => option_list(IpFamily::ALL.into_iter().map(|item| (item.as_str(), item.as_str()))),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMonitor {
    #[validate(required, max_length(255))]
    name: String,
    description: Sometimes<Option<String>>,
    tags: Sometimes<Option<String>>,
    #[validate(required)]
    #[serde(rename = "type")]
    monitor_type: MonitorType,
    #[validate(max_length(255))]
    target: Option<String>,
    method: Sometimes<Option<HttpMethod>>,
    #[validate(min_value(10))]
    interval_seconds: Sometimes<i32>,
    #[validate(min_value(1), max_value(120))]
    timeout_seconds: Sometimes<i32>,
    ip_family: Sometimes<IpFamily>,
    request_body: Sometimes<Option<String>>,
    conditions: Sometimes<Option<String>>,
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    follow_redirects: bool,
    #[serde(default)]
    verify_tls: bool,
}

pub async fn store(auth: Auth<User>, form: Valid<StoreMonitor>) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(nominal_config().api_managed, 403)?;

    let monitor = save_monitor(form_to_input(&form, true)?, None).await?;

    Ok(Redirect::to(format!("/admin/monitors/{}", monitor.id)).with("status", "Monitor created."))
}

pub async fn update(auth: Auth<User>, monitor: Monitor, form: Valid<StoreMonitor>) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(monitor.is_trashed() || nominal_config().api_managed, 404)?;

    let monitor = save_monitor(form_to_input(&form, false)?, Some(monitor)).await?;

    Ok(Redirect::to(format!("/admin/monitors/{}", monitor.id)).with("status", "Monitor saved."))
}

pub async fn check_now(auth: Auth<User>, mut monitor: Monitor) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(monitor.is_trashed(), 404)?;
    dispatch_monitor_check(&mut monitor, false).await?;

    Ok(Redirect::back().with("status", "Check queued."))
}

pub async fn pause(auth: Auth<User>, mut monitor: Monitor) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(monitor.is_trashed(), 404)?;
    pause_monitor(&mut monitor).await?;

    Ok(Redirect::back().with("status", "Monitor paused."))
}

pub async fn resume(auth: Auth<User>, mut monitor: Monitor) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    laravel::abort_if(monitor.is_trashed(), 404)?;
    resume_monitor(&mut monitor).await?;

    Ok(Redirect::back().with("status", "Monitor resumed."))
}

fn form_to_input(form: &StoreMonitor, creating: bool) -> laravel::Result<MonitorInput> {
    let target = form.target.clone().filter(|target| !target.trim().is_empty());
    if target.is_none() && form.monitor_type != MonitorType::Heartbeat {
        return Err(InvalidInput::new()
            .with("target", "The target field is required.")
            .into());
    }

    let tags = match &form.tags {
        Sometimes::Present(value) => Some(Some(normalize_tags(
            &value
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .map(str::to_string)
                .collect::<Vec<_>>(),
        ))),
        Sometimes::Missing if creating => Some(Some(Vec::new())),
        Sometimes::Missing => None,
    };

    let conditions = match &form.conditions {
        Sometimes::Present(value) => {
            let lines: Vec<String> = value
                .as_deref()
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect();

            Some((!lines.is_empty()).then_some(lines))
        }
        Sometimes::Missing if creating => Some(None),
        Sometimes::Missing => None,
    };

    Ok(MonitorInput {
        name: Some(form.name.clone()),
        description: form.description.present().cloned(),
        tags,
        monitor_type: Some(form.monitor_type),
        enabled: Some(form.enabled),
        interval_seconds: form.interval_seconds.present().copied(),
        timeout_seconds: form.timeout_seconds.present().copied(),
        ip_family: form.ip_family.present().copied(),
        target,
        method: form.method.present().copied().flatten(),
        request_body: form.request_body.present().map(|body| body.clone().unwrap_or_default()),
        follow_redirects: Some(form.follow_redirects),
        verify_tls: Some(form.verify_tls),
        conditions,
        ..MonitorInput::default()
    })
}

#[allow(dead_code)]
fn _authenticate() -> Authenticate {
    Authenticate
}
