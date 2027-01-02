use std::collections::BTreeMap;

use laravel::crypt::Encrypted;
use laravel::db::{Condition, Json};
use laravel::model::{BelongsToMany, HasMany, model, update};
use laravel::str::Uuid;
use laravel::time::{SignedDuration, Timestamp};

use crate::checking::{DatabaseUrl, redact_credentials, redact_unparsed};
use crate::enums::{
    BodyEncoding, DnsQueryType, HeartbeatSignal, HttpMethod, IpFamily, MonitorStatus, MonitorType, StartTls,
};
use crate::models::{
    CheckAggregate, CheckResult, Incident, MaintenanceWindow, MonitorCondition, MonitorNotificationChannel,
    NotificationChannel, Probe, ScheduledReport, StatusPage, StatusPageMonitor,
};

/// Monitors are soft deleted, so queries must add `Monitor::not_deleted()` themselves...
#[model]
pub struct Monitor {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub tags: Option<Json<Vec<String>>>,
    #[column("type")]
    #[serde(rename = "type")]
    pub monitor_type: MonitorType,
    #[default]
    pub enabled: bool,
    #[default]
    pub interval_seconds: i32,
    #[default]
    pub timeout_seconds: i32,
    #[default]
    pub ip_family: IpFamily,
    pub target: String,
    pub method: Option<HttpMethod>,
    /// Encrypted JSON object of header names to values, as written by PHP's `AsEncryptedArrayObject`...
    #[serde(skip)]
    pub request_headers: Option<Encrypted<String>>,
    pub request_body: Option<String>,
    #[default]
    pub request_body_encoding: BodyEncoding,
    pub dns_query_name: Option<String>,
    pub dns_query_type: Option<DnsQueryType>,
    pub heartbeat_token: Option<String>,
    pub heartbeat_slug: Option<String>,
    #[default]
    pub heartbeat_slug_enabled: bool,
    #[default]
    pub heartbeat_grace_seconds: i32,
    #[default]
    pub follow_redirects: bool,
    #[default]
    pub verify_tls: bool,
    #[default]
    pub starttls: StartTls,
    #[serde(skip)]
    pub proxy_url: Option<Encrypted<String>>,
    #[default]
    pub status: MonitorStatus,
    pub last_checked_at: Option<Timestamp>,
    pub last_heartbeat_at: Option<Timestamp>,
    pub heartbeat_started_at: Option<Timestamp>,
    pub next_check_at: Option<Timestamp>,
    pub last_status_changed_at: Option<Timestamp>,
    #[default]
    pub consecutive_successes: i32,
    #[default]
    pub consecutive_failures: i32,
    #[default]
    pub retention_days: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,

    #[belongs_to_many]
    pub probes: BelongsToMany<Probe>,
    #[has_many]
    pub conditions: HasMany<MonitorCondition>,
    #[has_many]
    pub check_results: HasMany<CheckResult>,
    #[has_many]
    pub check_aggregates: HasMany<CheckAggregate>,
    #[belongs_to_many]
    pub notification_channels: BelongsToMany<NotificationChannel, MonitorNotificationChannel>,
    #[belongs_to_many]
    pub maintenance_windows: BelongsToMany<MaintenanceWindow>,
    #[belongs_to_many(table = "status_page_monitor")]
    pub status_pages: BelongsToMany<StatusPage>,
    #[has_many]
    pub status_page_listings: HasMany<StatusPageMonitor>,
    #[belongs_to_many]
    pub incidents: BelongsToMany<Incident>,
    #[belongs_to_many(table = "scheduled_report_monitor")]
    pub scheduled_reports: BelongsToMany<ScheduledReport>,
}

impl Monitor {
    /// Re-reads a monitor and locks its row until the surrounding transaction ends.
    pub async fn lock(id: Uuid) -> laravel::Result<Self> {
        Monitor::query()
            .filter(Monitor::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    pub fn not_deleted() -> Condition {
        Monitor::deleted_at.is_null()
    }

    pub fn tagged(tag: &str) -> Condition {
        Monitor::tags.json_contains(tag)
    }

    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    pub async fn soft_delete(&mut self) -> laravel::Result<()> {
        update!(self {
            deleted_at: laravel::now(),
            heartbeat_slug: None::<String>,
            heartbeat_slug_enabled: false,
        })
        .await?;

        Ok(())
    }

    pub async fn restore(&mut self) -> laravel::Result<()> {
        update!(self {
            deleted_at: None::<Timestamp>
        })
        .await?;

        Ok(())
    }

    pub fn tag_list(&self) -> &[String] {
        self.tags.as_deref().map_or(&[], Vec::as_slice)
    }

    /// PHP encodes an empty header list as `[]`, so anything but an object reads as no headers...
    pub fn headers(&self) -> BTreeMap<String, String> {
        let Some(json) = self.request_headers.as_deref() else {
            return BTreeMap::new();
        };

        match serde_json::from_str(json) {
            Ok(serde_json::Value::Object(map)) => map
                .into_iter()
                .map(|(key, value)| match value {
                    serde_json::Value::String(value) => (key, value),
                    value => (key, value.to_string()),
                })
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    pub fn outbound_request_headers(&self) -> BTreeMap<String, String> {
        let mut headers = self.headers();

        if !headers.keys().any(|key| key.eq_ignore_ascii_case("user-agent")) {
            headers.insert("User-Agent".into(), "Nominal".into());
        }

        headers
    }

    pub fn outbound_proxy_url(&self) -> Option<&str> {
        if !self.monitor_type.uses_proxy() {
            return None;
        }

        self.proxy_url
            .as_deref()
            .map(String::as_str)
            .filter(|url| !url.is_empty())
    }

    pub fn is_due(&self) -> bool {
        if !self.enabled || self.status == MonitorStatus::Paused {
            return false;
        }

        self.next_check_at
            .is_some_and(|next| next <= laravel::now().timestamp())
    }

    /// The URL key a heartbeat client should ping, preferring the custom slug when it's enabled...
    pub fn heartbeat_key(&self) -> Option<&str> {
        let slug = self
            .heartbeat_slug
            .as_deref()
            .filter(|slug| self.heartbeat_slug_enabled && !slug.is_empty());

        slug.or(self.heartbeat_token.as_deref())
    }

    /// The heartbeat monitor a ping's URL key names: its token, or its enabled custom slug.
    pub async fn find_heartbeat(key: &str) -> laravel::Result<Option<Self>> {
        let heartbeats = || Monitor::not_deleted() & Monitor::monitor_type.eq(MonitorType::Heartbeat);

        if let Some(monitor) = Monitor::first_where(heartbeats() & Monitor::heartbeat_token.eq(key)).await? {
            return Ok(Some(monitor));
        }

        let slug = key.trim().to_lowercase();

        if slug.is_empty() {
            return Ok(None);
        }

        Monitor::first_where(heartbeats() & Monitor::heartbeat_slug_enabled.eq(true) & Monitor::heartbeat_slug.eq(slug))
            .await
    }

    /// The absolute URL a heartbeat client pings, with an optional `start`, `finish`, or `error`.
    pub fn heartbeat_url(&self, signal: Option<HeartbeatSignal>) -> Option<String> {
        if self.monitor_type != MonitorType::Heartbeat {
            return None;
        }

        let key = self.heartbeat_key().filter(|key| !key.is_empty())?;
        let url = laravel::url::to(&format!("/api/heartbeat/{key}"));

        Some(match signal {
            Some(signal) => format!("{url}/{}", signal.as_str()),
            None => url,
        })
    }

    /// `/embed/badges/{id}/status.svg|json`, or `/embed/badges/{id}/{kind}/{period}[/badge.svg]`.
    pub fn badge_url(&self, kind: &str, json: bool, period: Option<&str>) -> String {
        let mut path = format!("/embed/badges/{}/{kind}", self.id);

        if kind == "status" {
            return laravel::url::to(&format!("{path}.{}", if json { "json" } else { "svg" }));
        }

        if let Some(period) = period {
            path = format!("{path}/{period}");
        }

        if json {
            laravel::url::to(&path)
        } else {
            laravel::url::to(&format!("{path}/badge.svg"))
        }
    }

    pub fn badge_markdown(&self) -> String {
        format!(
            "![{name} status]({}) ![{name} uptime]({}) ![{name} latency]({})",
            self.badge_url("status", false, None),
            self.badge_url("uptime", false, Some("24h")),
            self.badge_url("latency", false, Some("24h")),
            name = self.name,
        )
    }

    /// How long a heartbeat may take to arrive: its interval plus its grace period.
    pub fn heartbeat_window_seconds(&self) -> i64 {
        i64::from(self.interval_seconds) + i64::from(self.heartbeat_grace_seconds.max(0))
    }

    pub fn next_check_after(&self, from: Timestamp) -> Timestamp {
        let seconds = if self.monitor_type.is_heartbeat() {
            self.heartbeat_window_seconds()
        } else {
            i64::from(self.interval_seconds)
        };

        from + SignedDuration::from_secs(seconds)
    }

    pub fn heartbeat_is_running(&self) -> bool {
        let cutoff = laravel::now().timestamp() - SignedDuration::from_secs(self.heartbeat_window_seconds());

        self.heartbeat_started_at.is_some_and(|started| started > cutoff)
    }

    /// The target without credentials, for places that show it outside the edit form.
    pub fn display_target(&self) -> String {
        if self.monitor_type.uses_database_url() {
            return match DatabaseUrl::parse(&self.target, self.monitor_type) {
                Ok(url) => redact_credentials(&url.redacted()),
                Err(_) => redact_unparsed(&self.target),
            };
        }

        redact_credentials(&self.target)
    }

    /// [`display_target`](Self::display_target) for alerts and public pages, which also hides
    /// the secret heartbeat token.
    pub fn public_target(&self) -> String {
        let target = self.display_target();

        match self.heartbeat_token.as_deref().filter(|token| !token.is_empty()) {
            Some(token) => target.replace(token, "***"),
            None => target,
        }
    }

    pub async fn active_maintenance_window(&self) -> laravel::Result<Option<MaintenanceWindow>> {
        MaintenanceWindow::query()
            .filter(MaintenanceWindow::active() & MaintenanceWindow::covers(self.id))
            .order_by(MaintenanceWindow::starts_at.desc())
            .first()
            .await
    }

    pub async fn is_under_maintenance(&self) -> laravel::Result<bool> {
        MaintenanceWindow::query()
            .filter(MaintenanceWindow::active() & MaintenanceWindow::covers(self.id))
            .exists()
            .await
    }

    pub async fn effective_status(&self) -> laravel::Result<MonitorStatus> {
        if self.is_under_maintenance().await? {
            return Ok(MonitorStatus::Maintenance);
        }

        Ok(self.status)
    }
}
