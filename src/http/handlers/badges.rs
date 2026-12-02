use laravel::prelude::*;
use laravel::str::Uuid;

use crate::badges::{BadgeKind, MonitorBadge, build_monitor_badge};
use crate::models::Monitor;

const HEADERS: [(&str, &str); 2] = [
    ("cache-control", "public, max-age=60"),
    ("access-control-allow-origin", "*"),
];

/// `GET /embed/badges/{monitor}/status.svg`
pub async fn status_svg(Params(monitor): Params<String>) -> laravel::Result<Response> {
    Ok(svg(&badge(&monitor, "status", None).await?))
}

/// `GET /embed/badges/{monitor}/status.json`
pub async fn status_json(Params(monitor): Params<String>) -> laravel::Result<Response> {
    Ok(json(&badge(&monitor, "status", None).await?))
}

/// `GET /embed/badges/{monitor}/{kind}/badge.svg`
pub async fn default_svg(Params((monitor, kind)): Params<(String, String)>) -> laravel::Result<Response> {
    Ok(svg(&windowed(&monitor, &kind, None).await?))
}

/// `GET /embed/badges/{monitor}/{kind}[/badge.json]`
pub async fn default_json(Params((monitor, kind)): Params<(String, String)>) -> laravel::Result<Response> {
    Ok(json(&windowed(&monitor, &kind, None).await?))
}

/// `GET /embed/badges/{monitor}/{kind}/{period}/badge.svg`
pub async fn windowed_svg(
    Params((monitor, kind, period)): Params<(String, String, String)>,
) -> laravel::Result<Response> {
    Ok(svg(&windowed(&monitor, &kind, Some(&period)).await?))
}

/// `GET /embed/badges/{monitor}/{kind}/{period}[/badge.json]`
pub async fn windowed_json(
    Params((monitor, kind, period)): Params<(String, String, String)>,
) -> laravel::Result<Response> {
    Ok(json(&windowed(&monitor, &kind, Some(&period)).await?))
}

/// Windowed routes take `uptime|latency` and a `[0-9]+[hd]` period.
async fn windowed(monitor: &str, kind: &str, period: Option<&str>) -> laravel::Result<MonitorBadge> {
    laravel::abort_unless(matches!(kind, "uptime" | "latency"), 404)?;

    if let Some(period) = period {
        let digits = period.trim_end_matches(['h', 'd']);
        let well_formed =
            period.len() == digits.len() + 1 && !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());

        laravel::abort_unless(well_formed, 404)?;
    }

    badge(monitor, kind, period).await
}

async fn badge(monitor: &str, kind: &str, period: Option<&str>) -> laravel::Result<MonitorBadge> {
    let monitor = find_monitor(monitor).await?;
    let kind = BadgeKind::parse(kind).ok_or_else(|| laravel::abort(404))?;

    build_monitor_badge(&monitor, kind, period)
        .await?
        .ok_or_else(|| laravel::abort(404))
}

async fn find_monitor(id: &str) -> laravel::Result<Monitor> {
    let id = id.parse::<Uuid>().map_err(|_| laravel::abort(404))?;

    Monitor::query()
        .filter(Monitor::id.eq(id) & Monitor::not_deleted())
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

fn svg(badge: &MonitorBadge) -> Response {
    badge
        .to_svg()
        .with_headers(HEADERS)
        .with_header("content-type", "image/svg+xml; charset=utf-8")
}

fn json(badge: &MonitorBadge) -> Response {
    Json(badge.to_json()).with_headers(HEADERS)
}
