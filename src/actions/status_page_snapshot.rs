use std::collections::{HashMap, HashSet};

use laravel::model::Relation as _;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::badges::format_milliseconds;
use crate::checking::redact_credentials;
use crate::enums::{MonitorStatus, StatusPageHealth, StatusPageTheme};
use crate::models::{
    CheckResult, Incident, IncidentUpdate, MaintenanceWindow, Monitor, Probe, StatusPage, StatusPageMonitor,
};

/// How many recent checks each status page card draws.
pub const RECENT_CHECKS: usize = 40;

/// A published page by its slug.
pub async fn public_status_page_by_slug(slug: &str) -> laravel::Result<Option<StatusPage>> {
    if slug.trim().is_empty() {
        return Ok(None);
    }

    StatusPage::query()
        .filter(StatusPage::is_published() & StatusPage::slug.eq(slug))
        .first()
        .await
}

/// The page whose custom domain is `host`. A known but unpublished domain is a 404 rather than
/// falling through to the app.
pub async fn public_status_page_by_host(host: &str) -> laravel::Result<Option<StatusPage>> {
    let Some(domain) = StatusPage::normalize_domain(Some(host)) else {
        return Ok(None);
    };

    if StatusPage::host_matches_app(host) {
        return Ok(None);
    }

    let Some(page) = StatusPage::query()
        .filter(StatusPage::custom_domain.eq(domain))
        .first()
        .await?
    else {
        return Ok(None);
    };

    laravel::abort_unless(page.published, 404)?;

    Ok(Some(page))
}

/// An instant as the server renders it in UTC; the page's script rewrites it in local time.
#[derive(Clone, Debug, Serialize)]
pub struct LocalTime {
    pub iso: String,
    pub day: String,
    pub datetime: String,
}

impl LocalTime {
    pub fn new(at: Timestamp) -> Self {
        Self {
            iso: at.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
            day: at.strftime("%a, %b %-d, %Y %-I:%M %p").to_string(),
            datetime: at.strftime("%Y-%m-%d %H:%M:%S").to_string(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PageView {
    pub name: String,
    pub slug: String,
    pub headline: Option<String>,
    pub description: Option<String>,
    pub logo_url: Option<String>,
    pub favicon_url: Option<String>,
    pub footer_text: Option<String>,
    pub custom_css: Option<String>,
    pub dark: bool,
    pub refresh_seconds: i32,
    pub home_url: String,
}

impl PageView {
    pub fn new(page: &StatusPage, on_custom_domain: bool) -> Self {
        Self {
            name: page.name.clone(),
            slug: page.slug.clone(),
            headline: filled(&page.headline),
            description: filled(&page.description),
            logo_url: filled(&page.logo_url),
            favicon_url: filled(&page.favicon_url),
            footer_text: filled(&page.footer_text),
            custom_css: filled(&page.custom_css),
            dark: page.theme == StatusPageTheme::Dark,
            refresh_seconds: page.refresh_seconds,
            home_url: home_url(page, on_custom_domain),
        }
    }
}

pub fn home_url(page: &StatusPage, on_custom_domain: bool) -> String {
    if on_custom_domain {
        laravel::url::to("/")
    } else {
        page.path_url()
    }
}

#[derive(Debug, Serialize)]
pub struct Badge {
    pub value: String,
    pub label: String,
}

impl Badge {
    /// A raw status string is shown capitalized, as the Blade component did.
    fn raw(value: &str) -> Self {
        let mut label = value.to_string();

        if let Some(first) = label.get_mut(0..1) {
            first.make_ascii_uppercase();
        }

        Self {
            value: value.to_string(),
            label,
        }
    }

    fn monitor(status: MonitorStatus, enabled: bool) -> Self {
        if !enabled {
            return Self {
                value: "disabled".into(),
                label: "Disabled".into(),
            };
        }

        Self {
            value: status.as_str().into(),
            label: status.badge_label().into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct IncidentSummary {
    pub title: String,
    pub url: String,
    pub badge: Badge,
    pub impact: &'static str,
    pub started: LocalTime,
    pub started_at: String,
    pub resolved_or_updated_at: String,
    pub latest_message: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WindowView {
    pub title: String,
    pub message: Option<String>,
    pub starts: LocalTime,
    pub ends: Option<LocalTime>,
}

#[derive(Debug, Serialize)]
pub struct ConditionView {
    pub passed: bool,
    pub expression: String,
}

#[derive(Debug, Serialize)]
pub struct BeatView {
    pub up: bool,
    pub checked: LocalTime,
    pub latency: String,
    pub message: Option<String>,
    pub probe: Option<String>,
    pub conditions: Vec<ConditionView>,
}

#[derive(Debug, Serialize)]
pub struct MonitorCard {
    pub name: String,
    pub target: Option<String>,
    pub tags: Vec<String>,
    pub maintenance: Option<String>,
    pub badge: Badge,
    pub padding: usize,
    pub beats: Vec<BeatView>,
    pub oldest_at: Option<String>,
    pub newest_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MonitorGroup {
    pub name: String,
    pub monitors: Vec<MonitorCard>,
}

#[derive(Debug, Serialize)]
pub struct HealthView {
    pub value: &'static str,
    pub label: &'static str,
}

/// Everything `status.show` renders for a page.
#[derive(Debug, Serialize)]
pub struct StatusPageSnapshot {
    pub page: PageView,
    pub health: HealthView,
    pub now: LocalTime,
    pub groups: Vec<MonitorGroup>,
    pub active_incidents: Vec<IncidentSummary>,
    pub scheduled_incidents: Vec<IncidentSummary>,
    pub past_incidents: Vec<IncidentSummary>,
    pub active_windows: Vec<WindowView>,
    pub scheduled_windows: Vec<WindowView>,
}

struct CoveringWindow {
    window: MaintenanceWindow,
    monitor_ids: HashSet<Uuid>,
}

impl CoveringWindow {
    fn covers(&self, monitor: &Monitor) -> bool {
        self.window.applies_to_all || self.monitor_ids.contains(&monitor.id)
    }
}

impl StatusPageSnapshot {
    pub async fn build(page: &StatusPage, on_custom_domain: bool) -> laravel::Result<Self> {
        let now = laravel::now().timestamp();
        let listings = page.listings().order_by(StatusPageMonitor::sort.asc()).get().await?;
        let monitor_ids: Vec<Uuid> = listings.iter().map(|listing| listing.monitor_id).collect();
        let monitors: HashMap<Uuid, Monitor> = if monitor_ids.is_empty() {
            HashMap::new()
        } else {
            Monitor::query()
                .filter(Monitor::id.is_in(monitor_ids.clone()) & Monitor::not_deleted())
                .get()
                .await?
                .into_iter()
                .map(|monitor| (monitor.id, monitor))
                .collect()
        };

        let listed: Vec<(&Monitor, String)> = listings
            .iter()
            .filter_map(|listing| {
                let monitor = monitors.get(&listing.monitor_id)?;
                let name = filled(&listing.public_name).unwrap_or_else(|| monitor.name.clone());

                Some((monitor, name))
            })
            .collect();

        let windows = covering_windows(&listed.iter().map(|(monitor, _)| monitor.id).collect::<Vec<_>>()).await?;
        let mut recent = load_recent_check_results(
            &listed.iter().map(|(monitor, _)| monitor.id).collect::<Vec<_>>(),
            RECENT_CHECKS,
        )
        .await?;
        let probes = if page.show_check_details {
            probe_names(recent.values().flatten()).await?
        } else {
            HashMap::new()
        };

        let mut statuses = Vec::new();
        let mut groups: Vec<MonitorGroup> = Vec::new();

        for (monitor, name) in &listed {
            let active_window = windows
                .iter()
                .find(|covering| covering.window.is_active_at(now) && covering.covers(monitor));
            let status = if active_window.is_some() {
                MonitorStatus::Maintenance
            } else {
                monitor.status
            };

            if monitor.enabled {
                statuses.push(status);
            }

            let checks = recent.remove(&monitor.id).unwrap_or_default();
            let card = MonitorCard {
                name: name.clone(),
                target: page.show_targets.then(|| monitor.public_target()),
                tags: if page.show_tags {
                    monitor.tag_list().to_vec()
                } else {
                    Vec::new()
                },
                maintenance: active_window
                    .filter(|_| page.show_maintenance_details)
                    .map(|covering| filled(&covering.window.message).unwrap_or_else(|| covering.window.title.clone())),
                badge: Badge::monitor(status, monitor.enabled),
                padding: RECENT_CHECKS.saturating_sub(checks.len()),
                oldest_at: checks.first().map(|check| iso(check.checked_at)),
                newest_at: checks.last().map(|check| iso(check.checked_at)),
                beats: checks
                    .iter()
                    .map(|check| beat(check, &probes, page.show_check_details))
                    .collect(),
            };

            let group = card.tags.first().cloned().unwrap_or_else(|| "Services".into());

            match groups.iter_mut().find(|existing| existing.name == group) {
                Some(existing) => existing.monitors.push(card),
                None => groups.push(MonitorGroup {
                    name: group,
                    monitors: vec![card],
                }),
            }
        }

        let incidents = page.incidents().order_by(Incident::started_at.desc()).get().await?;
        let health = StatusPageHealth::from_statuses(
            &statuses,
            &incidents
                .iter()
                .map(|incident| (incident.is_active(), incident.is_maintenance(), incident.impact))
                .collect::<Vec<_>>(),
        );

        let mut active_incidents = Vec::new();
        let mut scheduled_incidents = Vec::new();
        let mut past_incidents = Vec::new();

        for incident in &incidents {
            if incident.is_active() {
                active_incidents.push(summary(page, incident, on_custom_domain).await?);
            } else if incident.is_maintenance() {
                scheduled_incidents.push(summary(page, incident, on_custom_domain).await?);
            }

            if incident.is_resolved() && past_incidents.len() < 10 {
                past_incidents.push(summary(page, incident, on_custom_domain).await?);
            }
        }

        let window_view = |covering: &CoveringWindow| WindowView {
            title: if page.show_maintenance_details {
                covering.window.title.clone()
            } else {
                "Maintenance window".into()
            },
            message: filled(&covering.window.message).filter(|_| page.show_maintenance_details),
            starts: LocalTime::new(covering.window.starts_at),
            ends: covering.window.ends_at.map(LocalTime::new),
        };

        Ok(Self {
            page: PageView::new(page, on_custom_domain),
            health: HealthView {
                value: health.as_str(),
                label: health.label(),
            },
            now: LocalTime::new(now),
            groups,
            active_incidents,
            scheduled_incidents,
            past_incidents,
            active_windows: windows
                .iter()
                .filter(|covering| covering.window.is_active_at(now))
                .map(window_view)
                .collect(),
            scheduled_windows: windows
                .iter()
                .filter(|covering| covering.window.is_scheduled_at(now))
                .map(window_view)
                .collect(),
        })
    }
}

#[derive(Debug, Serialize)]
pub struct IncidentUpdateView {
    pub status: &'static str,
    pub message: String,
    pub posted: LocalTime,
}

/// Everything `status.incident` renders.
#[derive(Debug, Serialize)]
pub struct IncidentView {
    pub title: String,
    pub badge: Badge,
    pub impact: &'static str,
    pub started: LocalTime,
    pub resolved: Option<LocalTime>,
    pub affected: Vec<String>,
    pub updates: Vec<IncidentUpdateView>,
}

impl IncidentView {
    pub async fn build(incident: &Incident) -> laravel::Result<Self> {
        let updates = incident
            .updates()
            .order_by(IncidentUpdate::posted_at.desc())
            .get()
            .await?;
        let public_names: HashMap<Uuid, String> = StatusPageMonitor::query()
            .filter(StatusPageMonitor::status_page_id.eq(incident.status_page_id))
            .get()
            .await?
            .into_iter()
            .filter_map(|listing| Some((listing.monitor_id, filled(&listing.public_name)?)))
            .collect();
        let affected = incident
            .monitors()
            .query()
            .get()
            .await?
            .into_iter()
            .map(|monitor| public_names.get(&monitor.id).cloned().unwrap_or(monitor.name))
            .collect();

        Ok(Self {
            title: incident.title.clone(),
            badge: Badge::raw(incident.status.as_str()),
            impact: incident.impact.label(),
            started: LocalTime::new(incident.started_at),
            resolved: incident.resolved_at.map(LocalTime::new),
            affected,
            updates: updates
                .into_iter()
                .map(|update| IncidentUpdateView {
                    status: update.status.label(),
                    message: update.message,
                    posted: LocalTime::new(update.posted_at),
                })
                .collect(),
        })
    }
}

async fn summary(page: &StatusPage, incident: &Incident, on_custom_domain: bool) -> laravel::Result<IncidentSummary> {
    let latest = incident
        .updates()
        .order_by(IncidentUpdate::posted_at.desc())
        .first()
        .await?;

    Ok(IncidentSummary {
        title: incident.title.clone(),
        url: laravel::url::to(&page.incident_path(incident, on_custom_domain)),
        badge: Badge::raw(incident.status.as_str()),
        impact: incident.impact.label(),
        started: LocalTime::new(incident.started_at),
        started_at: iso(incident.started_at),
        resolved_or_updated_at: iso(incident.resolved_at.unwrap_or(incident.updated_at)),
        latest_message: latest.map(|update| update.message),
    })
}

/// Uncancelled windows that haven't ended and apply to every monitor or to one of these.
async fn covering_windows(monitor_ids: &[Uuid]) -> laravel::Result<Vec<CoveringWindow>> {
    if monitor_ids.is_empty() {
        return Ok(Vec::new());
    }

    let now = laravel::now().timestamp();
    let windows = MaintenanceWindow::query()
        .filter(
            MaintenanceWindow::cancelled_at.is_null()
                & (MaintenanceWindow::applies_to_all.eq(true)
                    | MaintenanceWindow::monitors.exists_where(Monitor::id.is_in(monitor_ids.to_vec())))
                & (MaintenanceWindow::ends_at.is_null() | MaintenanceWindow::ends_at.gt(now)),
        )
        .order_by(MaintenanceWindow::starts_at.asc())
        .get()
        .await?;

    let mut covering = Vec::with_capacity(windows.len());

    for window in windows {
        let monitor_ids = if window.applies_to_all {
            HashSet::new()
        } else {
            window
                .monitors()
                .query()
                .pluck(Monitor::id)
                .await?
                .into_iter()
                .collect()
        };

        covering.push(CoveringWindow { window, monitor_ids });
    }

    Ok(covering)
}

/// Each monitor's latest `limit` checks, oldest first.
pub async fn load_recent_check_results(
    monitor_ids: &[Uuid],
    limit: usize,
) -> laravel::Result<HashMap<Uuid, Vec<CheckResult>>> {
    let mut recent = HashMap::with_capacity(monitor_ids.len());

    for id in monitor_ids {
        if recent.contains_key(id) {
            continue;
        }

        let mut checks = CheckResult::query()
            .filter(CheckResult::monitor_id.eq(*id))
            .order_by(CheckResult::checked_at.desc())
            .order_by(CheckResult::id.desc())
            .limit(limit as u64)
            .get()
            .await?;
        checks.reverse();
        recent.insert(*id, checks);
    }

    Ok(recent)
}

pub async fn probe_names(checks: impl Iterator<Item = &CheckResult>) -> laravel::Result<HashMap<Uuid, String>> {
    let ids: Vec<Uuid> = checks
        .filter_map(|check| check.probe_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    if ids.is_empty() {
        return Ok(HashMap::new());
    }

    Ok(Probe::query()
        .filter(Probe::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|probe| (probe.id, probe.name))
        .collect())
}

fn beat(check: &CheckResult, probes: &HashMap<Uuid, String>, detailed: bool) -> BeatView {
    let mut view = BeatView {
        up: check.success,
        checked: LocalTime::new(check.checked_at),
        latency: check
            .latency_ms
            .map_or_else(|| "n/a".into(), |latency| format_milliseconds(i64::from(latency))),
        message: None,
        probe: None,
        conditions: Vec::new(),
    };

    if detailed {
        view.message = filled(&check.message).map(|message| redact_credentials(&message));
        view.probe = check
            .probe_id
            .and_then(|id| probes.get(&id))
            .filter(|name| !name.trim().is_empty())
            .cloned();
        view.conditions = check
            .condition_result_list()
            .iter()
            .map(|condition| ConditionView {
                passed: condition.passed,
                expression: condition.expression.clone(),
            })
            .collect();
    }

    view
}

fn iso(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn filled(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(String::from)
}
