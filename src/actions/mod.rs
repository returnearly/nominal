mod admin;
mod check_database;
mod check_dns;
mod check_heartbeat;
mod check_http;
mod check_monitor;
mod check_ping;
mod check_tcp;
mod check_tls;
mod check_udp;
mod check_websocket;
mod compute_monitor_uptime;
mod compute_uptime_report;
mod create_api_token;
mod dispatch_checks;
mod evaluate_alerting;
mod evaluate_check_conditions;
mod interface_auth;
mod lookup_domain_expiration;
mod maintenance_windows;
mod pause_monitor;
mod provision_initial_admin;
mod prune_check_results;
mod receive_heartbeat;
mod record_check_result;
mod rollup_check_aggregates;
mod save_monitor;
mod save_notification_channel;
mod save_scheduled_report;
mod scheduled_reports;
mod status_page_snapshot;
mod status_pages;

use std::time::Duration;

use crate::checking::{ProbeResult, SocketOutcome};
use crate::conditions::CheckContext;
use crate::models::Monitor;

pub use admin::{
    PushDeviceInput, TrendPoint, apply_probe_to_monitors, load_latency_trend, regenerate_browser_channel_keys,
    subscribe_push_device, test_notification_channel, unsubscribe_push_device,
};
pub use check_database::CheckDatabase;
pub use check_dns::CheckDns;
pub use check_heartbeat::CheckHeartbeat;
pub use check_http::CheckHttp;
pub use check_monitor::{CheckMonitor, CheckTransports};
pub use check_ping::CheckPing;
pub use check_tcp::CheckTcp;
pub use check_tls::CheckTls;
pub use check_udp::CheckUdp;
pub use check_websocket::CheckWebSocket;
pub use compute_monitor_uptime::{MonitorUptime, compute_monitor_uptime};
pub use compute_uptime_report::compute_uptime_report;
pub use create_api_token::create_api_token;
pub use dispatch_checks::{dispatch_due_checks, dispatch_monitor_check};
pub use evaluate_alerting::{alert_kind, evaluate_alerting};
pub use evaluate_check_conditions::{EvaluateCheckConditions, Evaluation};
pub use interface_auth::{ensure_anonymous_operator, provision_cloudflare_user};
pub use lookup_domain_expiration::{LookupDomainExpiration, detect_domain_expiration_condition};
pub use maintenance_windows::{
    MaintenanceWindowInput, cancel_maintenance_window, end_maintenance_window, end_monitor_maintenance,
    save_maintenance_window, start_monitor_maintenance,
};
pub use pause_monitor::{clear_monitor_statistics, pause_monitor, resume_monitor};
pub use provision_initial_admin::{AdminLogin, INITIAL_ADMIN_EMAIL, provision_initial_admin};
pub use prune_check_results::prune_check_results;
pub use receive_heartbeat::receive_heartbeat;
pub use record_check_result::record_check_result;
pub use rollup_check_aggregates::rollup_check_aggregates;
pub use save_monitor::{
    MonitorInput, default_condition_expressions, heartbeat_slug_validation_message, is_kebab_slug,
    normalize_heartbeat_slug, normalize_tags, save_monitor,
};
pub use save_notification_channel::{
    AlertPolicyInput, MAX_MINIMUM_OPEN_SECONDS, NotificationChannelInput, default_alert_thresholds,
    save_notification_channel, sync_monitor_channels, update_alert_policy,
};
pub use save_scheduled_report::{
    ScheduledReportInput, contains_invalid_recipient, normalize_recipients, save_scheduled_report,
};
pub use scheduled_reports::{
    next_scheduled_report_run, resolve_scheduled_report_monitors, resolve_scheduled_report_period,
    send_due_scheduled_reports, send_scheduled_report,
};
pub use status_page_snapshot::{
    IncidentView, LocalTime, PageView, StatusPageSnapshot, load_recent_check_results, probe_names,
    public_status_page_by_host, public_status_page_by_slug,
};
pub use status_pages::{
    IncidentInput, IncidentUpdateInput, StatusPageInput, StatusPageListingInput, add_incident_update, save_incident,
    save_status_page,
};

/// The `404` Laravel's `findOrFail` raised, which GraphQL clients still match on.
pub fn model_not_found(model: &str, id: impl std::fmt::Display) -> laravel::Error {
    laravel::abort_with(404, format!("No query results for model [App\\Models\\{model}] {id}"))
}

/// The longest a single network step of a check may take.
pub const MAX_TIMEOUT_SECONDS: i32 = 120;

/// The monitor's timeout; PHP stream timeouts of zero still wait briefly, so never go below a second.
pub(crate) fn timeout(monitor: &Monitor) -> Duration {
    Duration::from_secs(monitor.timeout_seconds.clamp(1, MAX_TIMEOUT_SECONDS) as u64)
}

/// Seconds until `expires_at`, like PHP's `$expiresAt->getTimestamp() - time()`.
pub(crate) fn seconds_until(expires_at: Option<laravel::time::Timestamp>) -> Option<i64> {
    expires_at.map(|expires_at| expires_at.as_second() - crate::checking::now().as_second())
}

/// The shared tail of every socket-style check: evaluate conditions over the outcome and build the result.
pub(crate) async fn socket_result(
    conditions: &EvaluateCheckConditions,
    monitor: &Monitor,
    expressions: &[String],
    outcome: SocketOutcome,
    context: CheckContext,
) -> ProbeResult {
    let error = if outcome.connected {
        None
    } else {
        outcome.message.clone()
    };
    let evaluation = conditions.handle(monitor, expressions, context, error).await;

    ProbeResult {
        success: evaluation.success,
        connected: outcome.connected,
        latency_ms: outcome.latency_ms,
        http_status: None,
        resolved_ip: outcome.ip,
        certificate_expires_at: outcome.certificate_expires_at,
        message: evaluation.message,
        condition_results: evaluation.outcomes,
        response_body: outcome.body,
        domain_expires_at: evaluation.domain_expires_at,
    }
}

/// The context every raw socket check exposes. JSON replies are decoded for `[BODY]` paths, and
/// the raw text stays available to a bare `[BODY]`.
pub(crate) fn socket_context(outcome: &SocketOutcome) -> CheckContext {
    CheckContext {
        response_time_ms: outcome.latency_ms,
        ip: outcome.ip.clone(),
        connected: outcome.connected,
        body: CheckContext::decode_body(outcome.body.as_deref()),
        raw_body: outcome.body.clone(),
        ..CheckContext::default()
    }
}
