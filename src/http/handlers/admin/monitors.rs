use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db::Condition;
use laravel::inertia::{self, Page, props};
use laravel::model::Relation as _;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::history::HistoryFilters;
use super::history::{self, CheckRow};
use super::list::{Sort, both};
use super::{Choice, FormErrors, all_tags, api_managed, choices, ensure_writable, live, toast, toast_error};
use crate::actions::{
    AlertPolicyInput, MAX_TIMEOUT_SECONDS, MaintenanceWindowInput, MonitorInput, MonitorUptime, TrendPoint,
    clear_monitor_statistics, compute_monitor_uptime, default_alert_thresholds, default_condition_expressions,
    dispatch_monitor_check, end_monitor_maintenance, load_latency_trend, load_recent_check_results, pause_monitor,
    probe_names, resume_monitor, save_monitor, start_monitor_maintenance, sync_monitor_channels, update_alert_policy,
};
use crate::checking::ProxyUrl;
use crate::conditions::ConditionEvaluator;
use crate::enums::{
    BodyEncoding, ConditionPlaceholder, DnsQueryType, HeartbeatSignal, HttpMethod, IpFamily, MonitorStatus,
    MonitorType, StartTls,
};
use crate::models::{CheckResult, MaintenanceWindow, Monitor, MonitorCondition, NotificationChannel, Probe};

const PER_PAGE: u64 = 48;
const RECENT_CHECKS: usize = 40;

#[derive(Serialize)]
struct MonitorCard {
    id: Uuid,
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    #[serde(rename = "type")]
    monitor_type: MonitorType,
    type_label: &'static str,
    target: String,
    status: MonitorStatus,
    paused: bool,
    enabled: bool,
    interval_seconds: i32,
    last_checked_at: Option<Timestamp>,
    consecutive_failures: i32,
    consecutive_successes: i32,
    recent: Vec<RecentCheck>,
    uptime: MonitorUptime,
}

impl MonitorCard {
    fn new(
        monitor: &Monitor,
        status: MonitorStatus,
        recent: &[CheckResult],
        probes: &HashMap<Uuid, String>,
        uptime: MonitorUptime,
    ) -> Self {
        Self {
            id: monitor.id,
            name: monitor.name.clone(),
            description: monitor.description.clone(),
            tags: monitor.tag_list().to_vec(),
            monitor_type: monitor.monitor_type,
            type_label: monitor.monitor_type.label(),
            target: monitor.display_target(),
            status,
            paused: monitor.status == MonitorStatus::Paused,
            enabled: monitor.enabled,
            interval_seconds: monitor.interval_seconds,
            last_checked_at: monitor.last_checked_at,
            consecutive_failures: monitor.consecutive_failures,
            consecutive_successes: monitor.consecutive_successes,
            recent: recent
                .iter()
                .map(|check| RecentCheck {
                    point: point(check),
                    message: check
                        .message
                        .as_deref()
                        .filter(|message| !message.trim().is_empty())
                        .map(shorten),
                    probe: check.probe_id.and_then(|id| probes.get(&id)).cloned(),
                })
                .collect(),
            uptime,
        }
    }
}

/// One bar of a monitor's recent checks.
#[derive(Serialize)]
struct RecentCheck {
    #[serde(flatten)]
    point: TrendPoint,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    probe: Option<String>,
}

/// The list carries up to 40 checks per monitor, so long messages are cut short.
fn shorten(message: &str) -> String {
    const LIMIT: usize = 300;

    match message.char_indices().nth(LIMIT) {
        Some((end, _)) => format!("{}…", &message[..end]),
        None => message.to_string(),
    }
}

fn point(check: &CheckResult) -> TrendPoint {
    TrendPoint {
        checked_at: check.checked_at,
        latency_ms: check.latency_ms,
        success: check.success,
    }
}

#[derive(Default, Serialize)]
struct Stats {
    up: u64,
    down: u64,
    maintenance: u64,
    pending: u64,
    paused: u64,
}

/// The monitors covered by an active maintenance window.
enum Maintenance {
    All,
    Some(HashSet<Uuid>),
}

impl Maintenance {
    async fn load() -> laravel::Result<Self> {
        let windows = MaintenanceWindow::query()
            .filter(MaintenanceWindow::active())
            .with(MaintenanceWindow::monitors)
            .get()
            .await?;

        if windows.iter().any(|window| window.applies_to_all) {
            return Ok(Self::All);
        }

        Ok(Self::Some(
            windows
                .iter()
                .flat_map(|window| window.monitors.iter().map(|monitor| monitor.id))
                .collect(),
        ))
    }

    fn status(&self, monitor: &Monitor) -> MonitorStatus {
        let covered = match self {
            Self::All => true,
            Self::Some(ids) => ids.contains(&monitor.id),
        };

        if covered {
            MonitorStatus::Maintenance
        } else {
            monitor.status
        }
    }

    fn filter(&self, status: MonitorStatus) -> Option<Condition> {
        match (self, status) {
            (Self::All, MonitorStatus::Maintenance) => None,
            (Self::All, _) => Some(Monitor::id.is_in(Vec::<Uuid>::new())),
            (Self::Some(ids), MonitorStatus::Maintenance) => {
                Some(Monitor::id.is_in(ids.iter().copied().collect::<Vec<_>>()))
            }
            (Self::Some(ids), status) => {
                Some(Monitor::status.eq(status) & Monitor::id.is_not_in(ids.iter().copied().collect::<Vec<_>>()))
            }
        }
    }

    async fn stats(&self) -> laravel::Result<Stats> {
        let mut stats = Stats::default();
        let count = async |status| {
            Monitor::query()
                .filter(Monitor::not_deleted())
                .filter(self.filter(status))
                .count()
                .await
        };

        stats.up = count(MonitorStatus::Up).await?;
        stats.down = count(MonitorStatus::Down).await?;
        stats.maintenance = count(MonitorStatus::Maintenance).await?;
        stats.pending = count(MonitorStatus::Pending).await?;
        stats.paused = count(MonitorStatus::Paused).await?;

        Ok(stats)
    }
}

#[laravel::query]
#[derive(Serialize)]
pub struct MonitorFilters {
    status: Option<MonitorStatus>,
    #[serde(rename = "type")]
    monitor_type: Option<MonitorType>,
    tag: Option<String>,
    #[validate(max_length(200))]
    q: Option<String>,
    sort: Option<String>,
    #[validate(one_of(["asc", "desc"]))]
    dir: Option<String>,
}

pub async fn index(Query(filters): Query<MonitorFilters>) -> laravel::Result<Page> {
    let maintenance = Maintenance::load().await?;
    let tags = all_tags().await?;

    let sort = Sort::new(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["name", "last_status_changed_at", "created_at"],
        ("name", false),
    );
    let search = filters.q.as_deref().map(str::trim).filter(|q| !q.is_empty()).map(|q| {
        let needle = q.to_lowercase();

        tags.iter()
            .filter(|tag| tag.to_lowercase().contains(&needle))
            .take(20)
            .fold(
                Monitor::name.contains(q) | Monitor::target.contains(q) | Monitor::description.contains(q),
                |condition, tag| condition | Monitor::tagged(tag),
            )
    });

    let monitors = Monitor::query()
        .filter(Monitor::not_deleted())
        .filter(filters.status.and_then(|status| maintenance.filter(status)))
        .filter(Monitor::monitor_type.eq_if_some(filters.monitor_type))
        .filter(filters.tag.as_deref().map(Monitor::tagged))
        .filter(search)
        .order_by(sort.order(match sort.column {
            "last_status_changed_at" => both!(Monitor::last_status_changed_at),
            "created_at" => both!(Monitor::created_at),
            _ => both!(Monitor::name),
        }))
        .order_by(sort.order(both!(Monitor::id)))
        .paginate(PER_PAGE)
        .await?
        .appends(&filters);

    let ids: Vec<Uuid> = monitors.items().iter().map(|monitor| monitor.id).collect();
    let uptimes = compute_monitor_uptime(&ids).await?;
    let recent = load_recent_check_results(&ids, RECENT_CHECKS).await?;
    let probes = probe_names(recent.values().flatten()).await?;

    let monitors = monitors.map(|monitor| {
        MonitorCard::new(
            &monitor,
            maintenance.status(&monitor),
            recent.get(&monitor.id).map_or(&[], Vec::as_slice),
            &probes,
            uptimes.get(&monitor.id).copied().unwrap_or_default(),
        )
    });

    Ok(inertia::render(
        "Monitors/Index",
        props! {
            monitors => live(monitors, "monitors")?,
            stats => live(maintenance.stats().await?, "monitors")?,
            filters,
            tags,
            types => choices(MonitorType::ALL, MonitorType::as_str, MonitorType::label),
        },
    ))
}

#[derive(Serialize)]
struct MonitorDetail {
    #[serde(flatten)]
    card: MonitorCard,
    method: Option<HttpMethod>,
    timeout_seconds: i32,
    retention_days: i32,
    follow_redirects: bool,
    verify_tls: bool,
    starttls: Option<&'static str>,
    heartbeat_grace_seconds: i32,
    dns_query: Option<String>,
    next_check_at: Option<Timestamp>,
    last_status_changed_at: Option<Timestamp>,
    last_heartbeat_at: Option<Timestamp>,
    certificate_expires_at: Option<Timestamp>,
    domain_expires_at: Option<Timestamp>,
    conditions: Vec<String>,
    probes: Vec<String>,
    channels: Vec<String>,
    heartbeat_urls: Vec<Choice>,
    badge_markdown: String,
    maintenance: Option<ActiveWindow>,
    direct_maintenance: bool,
}

#[derive(Serialize)]
struct ActiveWindow {
    id: Uuid,
    title: String,
    message: Option<String>,
    ends_at: Option<Timestamp>,
}

fn heartbeat_urls(monitor: &Monitor) -> Vec<Choice> {
    let mut urls: Vec<Choice> = [
        ("Heartbeat URL", None),
        ("Start URL", Some(HeartbeatSignal::Start)),
        ("Finish URL", Some(HeartbeatSignal::Finish)),
        ("Error URL", Some(HeartbeatSignal::Error)),
    ]
    .into_iter()
    .filter_map(|(label, signal)| Some(Choice::new(monitor.heartbeat_url(signal)?, label)))
    .collect();

    if monitor.monitor_type.is_heartbeat()
        && monitor.heartbeat_slug_enabled
        && let Some(token) = &monitor.heartbeat_token
    {
        urls.push(Choice::new(
            laravel::url::to(&format!("/api/heartbeat/{token}")),
            "Secret URL",
        ));
    }

    urls
}

async fn conditions(monitor: &Monitor) -> laravel::Result<Vec<String>> {
    monitor
        .conditions()
        .order_by(MonitorCondition::sort.asc())
        .pluck(MonitorCondition::expression)
        .await
}

pub async fn show(monitor: Monitor, Query(filters): Query<HistoryFilters>) -> laravel::Result<Page> {
    laravel::abort_if(monitor.is_trashed(), 404)?;

    let uptime = compute_monitor_uptime(&[monitor.id])
        .await?
        .remove(&monitor.id)
        .unwrap_or_default();
    let recent = load_recent_check_results(&[monitor.id], RECENT_CHECKS)
        .await?
        .remove(&monitor.id)
        .unwrap_or_default();
    let window = monitor.active_maintenance_window().await?;
    let direct_maintenance = window.is_some()
        && MaintenanceWindow::query()
            .filter(
                MaintenanceWindow::active()
                    & MaintenanceWindow::applies_to_all.eq(false)
                    & MaintenanceWindow::monitors.exists_where(Monitor::id.eq(monitor.id)),
            )
            .exists()
            .await?;
    let status = if window.is_some() {
        MonitorStatus::Maintenance
    } else {
        monitor.status
    };

    let mut trend = load_latency_trend(monitor.id, 24).await?;
    let hourly = trend.len() > 1;
    if !hourly {
        trend = recent.iter().map(point).collect();
    }

    let detail = MonitorDetail {
        card: MonitorCard::new(&monitor, status, &recent, &probe_names(recent.iter()).await?, uptime),
        heartbeat_grace_seconds: monitor.heartbeat_grace_seconds,
        starttls: (monitor.monitor_type == MonitorType::Tls).then(|| monitor.starttls.label()),
        method: monitor.method,
        timeout_seconds: monitor.timeout_seconds,
        retention_days: monitor.retention_days,
        follow_redirects: monitor.follow_redirects,
        verify_tls: monitor.verify_tls,
        dns_query: monitor
            .dns_query_name
            .as_ref()
            .map(|name| format!("{} {name}", monitor.dns_query_type.map_or("", DnsQueryType::as_str))),
        next_check_at: monitor.next_check_at,
        last_status_changed_at: monitor.last_status_changed_at,
        last_heartbeat_at: monitor.last_heartbeat_at,
        certificate_expires_at: recent.iter().rev().find_map(|check| check.certificate_expires_at),
        domain_expires_at: recent.iter().rev().find_map(|check| check.domain_expires_at),
        conditions: conditions(&monitor).await?,
        probes: monitor
            .probes()
            .query()
            .order_by(Probe::name.asc())
            .pluck(Probe::name)
            .await?,
        channels: monitor
            .notification_channels()
            .query()
            .order_by(NotificationChannel::name.asc())
            .pluck(NotificationChannel::name)
            .await?,
        heartbeat_urls: heartbeat_urls(&monitor),
        badge_markdown: monitor.badge_markdown(),
        maintenance: window.map(|window| ActiveWindow {
            id: window.id,
            title: window.title,
            message: window.message,
            ends_at: window.ends_at,
        }),
        direct_maintenance,
    };

    let [primary, newest, tiebreak] = history::order(&filters);
    let history = CheckResult::query()
        .with((CheckResult::monitor, CheckResult::probe))
        .filter(CheckResult::monitor_id.eq(monitor.id))
        .order_by(primary)
        .order_by(newest)
        .order_by(tiebreak)
        .simple_paginate(history::PER_PAGE)
        .await?
        .appends(&filters)
        .map(CheckRow::new);

    let channel = format!("monitors.{}", monitor.id);

    Ok(inertia::render(
        "Monitors/Show",
        props! {
            monitor => live(detail, &channel)?,
            history => live(history, &channel)?,
            trend => live(trend, &channel)?,
            hourly,
            filters,
        },
    ))
}

#[derive(Serialize)]
struct MonitorForm {
    id: Option<Uuid>,
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    #[serde(rename = "type")]
    monitor_type: MonitorType,
    target: String,
    method: Option<HttpMethod>,
    ip_family: IpFamily,
    interval_seconds: i32,
    timeout_seconds: i32,
    retention_days: i32,
    enabled: bool,
    follow_redirects: bool,
    verify_tls: bool,
    starttls: StartTls,
    request_body_encoding: BodyEncoding,
    heartbeat_grace_seconds: i32,
    proxy_url: Option<String>,
    request_headers: Vec<Header>,
    request_body: Option<String>,
    dns_query_name: Option<String>,
    dns_query_type: Option<DnsQueryType>,
    heartbeat_slug: Option<String>,
    heartbeat_slug_enabled: bool,
    conditions: Vec<String>,
    probe_ids: Vec<Uuid>,
    channel_ids: Vec<Uuid>,
    alert_policies: Vec<AlertPolicy>,
}

#[derive(Serialize)]
struct AlertPolicy {
    channel_id: Uuid,
    failure_threshold: i32,
    success_threshold: i32,
    send_on_resolved: bool,
    reminder_interval_seconds: Option<i32>,
}

#[derive(Serialize)]
struct Header {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct TypeInfo {
    value: MonitorType,
    label: &'static str,
    http: bool,
    headers: bool,
    body: bool,
    dns: bool,
    tls: bool,
    proxy: bool,
    database: bool,
    outbound: bool,
    failure_threshold: i32,
    success_threshold: i32,
    conditions: Vec<String>,
    placeholders: &'static [ConditionPlaceholder],
}

#[derive(Serialize)]
struct PlaceholderInfo {
    comparators: &'static [crate::enums::ConditionComparator],
    comparator: crate::enums::ConditionComparator,
    value: &'static str,
}

#[laravel::query]
pub struct CreateQuery {
    replicate: Option<Uuid>,
}

pub async fn create(Query(query): Query<CreateQuery>) -> laravel::Result<Page> {
    ensure_writable()?;

    let source = match query.replicate {
        Some(id) => Monitor::first_where(Monitor::not_deleted() & Monitor::id.eq(id)).await?,
        None => None,
    };

    form_page(source, true).await
}

pub async fn edit(monitor: Monitor) -> laravel::Result<Page> {
    laravel::abort_if(monitor.is_trashed(), 404)?;

    form_page(Some(monitor), false).await
}

async fn default_probes() -> laravel::Result<Vec<Uuid>> {
    Probe::query().filter(Probe::defaults()).pluck(Probe::id).await
}

async fn form_page(monitor: Option<Monitor>, creating: bool) -> laravel::Result<Page> {
    let defaults = default_probes().await?;
    let urls = match &monitor {
        Some(monitor) if !creating => heartbeat_urls(monitor),
        _ => Vec::new(),
    };

    let form = match monitor {
        Some(monitor) => {
            let mut conditions = conditions(&monitor).await?;
            let mut probe_ids = monitor.probes().query().pluck(Probe::id).await?;

            if creating && monitor.monitor_type.uses_outbound_probe() {
                if conditions.is_empty() {
                    conditions = default_condition_expressions(monitor.monitor_type);
                }
                if probe_ids.is_empty() {
                    probe_ids.clone_from(&defaults);
                }
            }

            let target = if creating && monitor.target.starts_with("/api/heartbeat/") {
                String::new()
            } else {
                monitor.target.clone()
            };

            let links = monitor.notification_channels().joined().get().await?;

            MonitorForm {
                starttls: monitor.starttls,
                request_body_encoding: monitor.request_body_encoding,
                heartbeat_grace_seconds: monitor.heartbeat_grace_seconds,
                id: (!creating).then_some(monitor.id),
                name: if creating {
                    copy_name(&monitor.name)
                } else {
                    monitor.name.clone()
                },
                description: monitor.description.clone(),
                tags: monitor.tag_list().to_vec(),
                monitor_type: monitor.monitor_type,
                target,
                method: monitor.method,
                ip_family: monitor.ip_family,
                interval_seconds: monitor.interval_seconds,
                timeout_seconds: monitor.timeout_seconds,
                retention_days: monitor.retention_days,
                enabled: monitor.enabled,
                follow_redirects: monitor.follow_redirects,
                verify_tls: monitor.verify_tls,
                proxy_url: monitor.proxy_url.as_deref().cloned(),
                request_headers: monitor
                    .headers()
                    .into_iter()
                    .map(|(name, value)| Header { name, value })
                    .collect(),
                request_body: monitor.request_body.clone(),
                dns_query_name: monitor.dns_query_name.clone(),
                dns_query_type: monitor.dns_query_type,
                heartbeat_slug: monitor.heartbeat_slug.clone().filter(|_| !creating),
                heartbeat_slug_enabled: monitor.heartbeat_slug_enabled && !creating,
                conditions,
                probe_ids,
                channel_ids: links.iter().map(|link| link.model.id).collect(),
                alert_policies: links
                    .into_iter()
                    .map(|link| AlertPolicy {
                        channel_id: link.model.id,
                        failure_threshold: link.join.failure_threshold,
                        success_threshold: link.join.success_threshold,
                        send_on_resolved: link.join.send_on_resolved,
                        reminder_interval_seconds: link.join.reminder_interval_seconds,
                    })
                    .collect(),
            }
        }
        None => MonitorForm {
            id: None,
            name: String::new(),
            description: None,
            tags: Vec::new(),
            monitor_type: MonitorType::Http,
            target: String::new(),
            method: Some(HttpMethod::Get),
            ip_family: IpFamily::Any,
            interval_seconds: 60,
            timeout_seconds: 10,
            retention_days: 30,
            enabled: true,
            follow_redirects: true,
            verify_tls: true,
            proxy_url: None,
            request_headers: Vec::new(),
            request_body: None,
            dns_query_name: None,
            dns_query_type: None,
            heartbeat_slug: None,
            heartbeat_slug_enabled: false,
            conditions: default_condition_expressions(MonitorType::Http),
            probe_ids: defaults.clone(),
            channel_ids: Vec::new(),
            alert_policies: Vec::new(),
            starttls: StartTls::Auto,
            request_body_encoding: BodyEncoding::Text,
            heartbeat_grace_seconds: 0,
        },
    };

    let types: Vec<TypeInfo> = MonitorType::ALL
        .into_iter()
        .map(|kind| TypeInfo {
            value: kind,
            label: kind.label(),
            http: kind.uses_http_request(),
            headers: kind.uses_request_headers(),
            body: kind.uses_request_body(),
            dns: kind.uses_dns_query(),
            tls: kind.uses_verify_tls(),
            proxy: kind.uses_proxy(),
            database: kind.uses_database_url(),
            outbound: kind.uses_outbound_probe(),
            failure_threshold: default_alert_thresholds(kind).0,
            success_threshold: default_alert_thresholds(kind).1,
            conditions: default_condition_expressions(kind),
            placeholders: ConditionPlaceholder::for_type(kind),
        })
        .collect();
    let placeholders: BTreeMap<_, _> = ConditionPlaceholder::ALL
        .into_iter()
        .map(|placeholder| {
            (
                placeholder.as_str(),
                PlaceholderInfo {
                    comparators: placeholder.comparators(),
                    comparator: placeholder.default_comparator(),
                    value: placeholder.default_value(),
                },
            )
        })
        .collect();
    let probes: Vec<Choice> = Probe::query()
        .order_by(Probe::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|probe| {
            let label = if probe.enabled {
                probe.name
            } else {
                format!("{} (disabled)", probe.name)
            };
            Choice::new(probe.id, label)
        })
        .collect();
    let channels: Vec<Choice> = NotificationChannel::query()
        .order_by(NotificationChannel::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|channel| Choice::new(channel.id, channel.name))
        .collect();

    Ok(inertia::render(
        "Monitors/Form",
        props! {
            monitor => form,
            readOnly => api_managed(),
            heartbeatUrls => urls,
            defaultProbes => defaults,
            types,
            placeholders,
            probes,
            channels,
            tags => all_tags().await?,
            methods => choices(HttpMethod::ALL, HttpMethod::as_str, HttpMethod::as_str),
            startTlsOptions => choices(StartTls::ALL, StartTls::as_str, StartTls::label),
            bodyEncodings => choices(BodyEncoding::ALL, BodyEncoding::as_str, BodyEncoding::label),
            dnsTypes => choices(DnsQueryType::ALL, DnsQueryType::as_str, DnsQueryType::as_str),
            ipFamilies => vec![
                Choice::new("any", "Any"),
                Choice::new("ipv4", "IPv4"),
                Choice::new("ipv6", "IPv6"),
            ],
        },
    ))
}

fn copy_name(name: &str) -> String {
    const SUFFIX: &str = " (copy)";
    let kept: String = name.chars().take(255 - SUFFIX.len()).collect();

    format!("{}{SUFFIX}", kept.trim_end())
}

#[laravel::input]
pub struct HeaderInput {
    #[validate(required, max_length(255), label = "header name")]
    name: String,
    value: Option<String>,
}

#[laravel::input]
pub struct PolicyInput {
    #[validate(required)]
    channel_id: Uuid,
    #[validate(required, min_value(1), max_value(1000), label = "failure threshold")]
    failure_threshold: i32,
    #[validate(required, min_value(1), max_value(1000), label = "success threshold")]
    success_threshold: i32,
    #[serde(default)]
    send_on_resolved: bool,
    #[validate(min_value(0), max_value(31_536_000), label = "reminder interval")]
    reminder_interval_seconds: Option<i32>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMonitor {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(4000))]
    description: Option<String>,
    #[validate(max_items(32), each(max_length(64)))]
    #[serde(default)]
    tags: Vec<String>,
    #[validate(required, label = "type")]
    #[serde(rename = "type")]
    monitor_type: MonitorType,
    #[validate(max_length(255))]
    target: Option<String>,
    method: Option<HttpMethod>,
    ip_family: Option<IpFamily>,
    #[validate(min_value(10), max_value(31_536_000), label = "interval")]
    interval_seconds: Option<i32>,
    #[validate(min_value(1), label = "timeout")]
    timeout_seconds: Option<i32>,
    #[validate(min_value(1), max_value(3650), label = "retention")]
    retention_days: Option<i32>,
    enabled: Option<bool>,
    follow_redirects: Option<bool>,
    verify_tls: Option<bool>,
    starttls: Option<StartTls>,
    request_body_encoding: Option<BodyEncoding>,
    #[validate(min_value(0), max_value(31_536_000), label = "grace period")]
    heartbeat_grace_seconds: Option<i32>,
    #[validate(max_length(2048))]
    proxy_url: Option<String>,
    #[validate(max_items(100))]
    #[serde(default)]
    request_headers: Vec<HeaderInput>,
    request_body: Option<String>,
    #[validate(max_length(255), label = "query name")]
    dns_query_name: Option<String>,
    dns_query_type: Option<DnsQueryType>,
    #[validate(max_length(64), label = "slug")]
    heartbeat_slug: Option<String>,
    #[serde(default)]
    heartbeat_slug_enabled: bool,
    #[validate(max_items(100), each(required, max_length(255)))]
    #[serde(default)]
    conditions: Vec<String>,
    #[validate(each(exists(Probe::id)))]
    #[serde(default)]
    probe_ids: Vec<Uuid>,
    #[validate(each(exists(NotificationChannel::id)))]
    #[serde(default)]
    channel_ids: Vec<Uuid>,
    #[validate(distinct(channel_id))]
    #[serde(default)]
    alert_policies: Vec<PolicyInput>,
}

impl StoreMonitor {
    fn validate(&self, stored: &[String]) -> laravel::Result<()> {
        let kind = self.monitor_type;
        let mut errors = InvalidInput::new();

        if kind.uses_outbound_probe() && self.target.is_none() {
            errors.add("target", "The target field is required.");
        }
        if kind.uses_dns_query() && self.dns_query_name.is_none() {
            errors.add("dns_query_name", "The query name field is required.");
        }
        if kind.uses_proxy()
            && let Err(error) = ProxyUrl::try_parse(self.proxy_url.as_deref())
        {
            errors.add("proxy_url", error.to_string());
        }
        if kind.uses_outbound_probe() {
            for (index, condition) in self.conditions.iter().enumerate() {
                if stored.iter().any(|known| known.trim() == condition.trim()) {
                    continue;
                }
                if let Err(error) = ConditionEvaluator::validate(condition.trim()) {
                    errors.add(format!("conditions.{index}"), error.to_string());
                }
            }
        }

        if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
    }

    async fn save(self, monitor: Option<Monitor>) -> laravel::Result<Monitor> {
        let stored = match &monitor {
            Some(monitor) => conditions(monitor).await?,
            None => Vec::new(),
        };
        self.validate(&stored)?;

        // A longer timeout set through the API may stay, so the monitor remains editable.
        let longest = monitor.as_ref().map_or(MAX_TIMEOUT_SECONDS, |monitor| {
            monitor.timeout_seconds.max(MAX_TIMEOUT_SECONDS)
        });
        if self.timeout_seconds.is_some_and(|seconds| seconds > longest) {
            return Err(super::invalid(
                "timeout_seconds",
                format!("The timeout field must not be greater than {longest}."),
            ));
        }

        let heartbeat = self.monitor_type.is_heartbeat();
        let target = match &monitor {
            Some(monitor) if heartbeat && !monitor.monitor_type.is_heartbeat() => Some("heartbeat".into()),
            None if heartbeat => None,
            _ => self.target,
        };
        let input = MonitorInput {
            name: Some(self.name),
            description: Some(self.description),
            tags: Some(Some(self.tags)),
            monitor_type: Some(self.monitor_type),
            enabled: self.enabled,
            interval_seconds: self.interval_seconds,
            timeout_seconds: self.timeout_seconds,
            ip_family: self.ip_family,
            target,
            method: self.method,
            request_headers: Some(
                self.request_headers
                    .into_iter()
                    .map(|header| (header.name, header.value.unwrap_or_default()))
                    .collect(),
            ),
            request_body: Some(self.request_body.unwrap_or_default()),
            dns_query_name: Some(self.dns_query_name.unwrap_or_default()),
            dns_query_type: self.dns_query_type,
            heartbeat_slug: Some(self.heartbeat_slug.filter(|_| self.heartbeat_slug_enabled)),
            heartbeat_slug_enabled: Some(self.heartbeat_slug_enabled),
            follow_redirects: self.follow_redirects,
            verify_tls: self.verify_tls,
            starttls: self.starttls,
            request_body_encoding: self.request_body_encoding,
            heartbeat_grace_seconds: self.heartbeat_grace_seconds,
            proxy_url: Some(self.proxy_url.unwrap_or_default()),
            retention_days: self.retention_days,
            conditions: Some(Some(self.conditions).filter(|conditions| !conditions.is_empty())),
            probe_ids: Some(Some(self.probe_ids).filter(|ids| !ids.is_empty())),
        };
        let channel_ids = self.channel_ids;
        let policies = self.alert_policies;

        laravel::db::transaction(async |_| {
            let monitor = Box::pin(save_monitor(input, monitor)).await.for_form()?;
            sync_monitor_channels(&monitor, &channel_ids).await?;

            for policy in policies {
                if !channel_ids.contains(&policy.channel_id) {
                    continue;
                }
                let input = AlertPolicyInput {
                    failure_threshold: Some(policy.failure_threshold),
                    success_threshold: Some(policy.success_threshold),
                    send_on_resolved: Some(policy.send_on_resolved),
                    reminder_interval_seconds: Some(policy.reminder_interval_seconds),
                };
                update_alert_policy(&monitor, policy.channel_id, input)
                    .await
                    .for_form()?;
            }

            Ok(monitor)
        })
        .await
    }
}

pub async fn store(Valid(form): Valid<StoreMonitor>) -> laravel::Result<Redirect> {
    ensure_writable()?;
    let monitor = Box::pin(form.save(None)).await?;

    toast("Monitor created.", redirect!(show, &monitor))
}

pub async fn update(monitor: Monitor, Valid(form): Valid<StoreMonitor>) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;
    ensure_writable()?;
    let monitor = Box::pin(form.save(Some(monitor))).await?;

    toast("Monitor saved.", redirect!(show, &monitor))
}

pub async fn destroy(mut monitor: Monitor) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;
    ensure_writable()?;
    monitor.soft_delete().await?;

    toast("Monitor deleted.", redirect!(index))
}

pub async fn check_now(mut monitor: Monitor) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;

    match dispatch_monitor_check(&mut monitor, false).await? {
        0 => toast_error(
            "No check was queued. One may already be waiting, or no enabled probe is assigned.",
            Redirect::back(),
        ),
        1 => toast("Check queued.", Redirect::back()),
        queued => toast(format!("{queued} checks queued."), Redirect::back()),
    }
}

pub async fn pause(mut monitor: Monitor) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;
    pause_monitor(&mut monitor).await?;

    toast("Monitor paused.", Redirect::back())
}

pub async fn resume(mut monitor: Monitor) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;
    resume_monitor(&mut monitor).await?;

    toast("Monitor resumed.", Redirect::back())
}

pub async fn clear_statistics(mut monitor: Monitor) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;
    clear_monitor_statistics(&mut monitor).await?;

    toast("Statistics cleared.", Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct StartMaintenance {
    #[validate(required, max_length(255))]
    title: String,
    message: Option<String>,
    ends_at: Option<Timestamp>,
}

pub async fn start_maintenance(monitor: Monitor, Valid(form): Valid<StartMaintenance>) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;

    start_monitor_maintenance(
        &monitor,
        MaintenanceWindowInput {
            title: Some(form.title),
            message: Some(form.message),
            ends_at: Some(form.ends_at),
            ..MaintenanceWindowInput::default()
        },
    )
    .await
    .for_form()?;

    toast("Maintenance started.", Redirect::back())
}

pub async fn end_maintenance(monitor: Monitor) -> laravel::Result<Redirect> {
    laravel::abort_if(monitor.is_trashed(), 404)?;
    end_monitor_maintenance(&monitor).await?;

    toast("Maintenance ended.", Redirect::back())
}
