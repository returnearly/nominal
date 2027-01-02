use laravel::notification;
use laravel::notification::Selected;
use serde_json::{Map, Value, json};

use super::channels::{ChannelMail, MailContent, PagerDuty, WebPush, WebPushPayload, Webhook};
use super::pager_duty::PagerDutyEvent;
use crate::checking::{ProbeResult, redact_credentials};
use crate::enums::{AlertKind, NotificationChannelType};
use crate::models::{Monitor, NotificationChannel};

pub struct MonitorAlert {
    pub monitor: Monitor,
    pub result: ProbeResult,
    pub kind: AlertKind,
    /// How long the outage alert was open, for recoveries.
    pub downtime_seconds: Option<i64>,
}

#[notification]
impl MonitorAlert {
    #[via(ChannelMail)]
    fn email(&self, _channel: &NotificationChannel) -> MailContent {
        self.mail_content()
    }

    #[via(Webhook)]
    fn webhook(&self, channel: &NotificationChannel) -> Value {
        match channel.channel_type {
            NotificationChannelType::Discord => json!({ "content": self.text() }),
            NotificationChannelType::Webhook => self.webhook_payload(),
            _ => json!({ "text": self.text() }),
        }
    }

    #[via(PagerDuty)]
    fn pager_duty(&self, _channel: &NotificationChannel) -> Vec<Value> {
        vec![self.pager_duty_event().to_json()]
    }

    #[via(WebPush)]
    fn web_push(&self, _channel: &NotificationChannel) -> WebPushPayload {
        WebPushPayload {
            title: self.headline(),
            body: self.text(),
            url: self.monitor_url(),
            require_devices: false,
        }
    }

    fn channels(&self, channel: &NotificationChannel, channels: &mut Selected<Self, NotificationChannel>) {
        match channel.channel_type {
            NotificationChannelType::Mail => channels.add(ChannelMail),
            NotificationChannelType::Slack
            | NotificationChannelType::MicrosoftTeams
            | NotificationChannelType::Discord
            | NotificationChannelType::Webhook => channels.add(Webhook),
            NotificationChannelType::Pagerduty => channels.add(PagerDuty),
            NotificationChannelType::Browser => channels.add(WebPush),
        };
    }
}

impl MonitorAlert {
    pub fn headline(&self) -> String {
        match self.kind {
            AlertKind::Down => "Nominal: monitor is down".into(),
            AlertKind::Recovered => match self.downtime_label() {
                Some(downtime) => format!("Nominal: monitor recovered after {downtime}"),
                None => "Nominal: monitor recovered".into(),
            },
            AlertKind::Reminder => "Nominal: monitor is still down".into(),
        }
    }

    fn reported_downtime(&self) -> Option<i64> {
        match self.kind {
            AlertKind::Recovered => self.downtime_seconds.map(|seconds| seconds.max(0)),
            AlertKind::Down | AlertKind::Reminder => None,
        }
    }

    fn downtime_label(&self) -> Option<String> {
        self.reported_downtime().map(format_downtime)
    }

    pub fn text(&self) -> String {
        let detail = self
            .message()
            .map(|message| format!(" — {message}"))
            .unwrap_or_default();
        let runbook = self
            .description()
            .map(|description| format!("\n{description}"))
            .unwrap_or_default();

        format!(
            "{} ({} → {}){detail}{runbook}",
            self.headline(),
            self.monitor.name,
            self.monitor.public_target()
        )
    }

    pub fn mail_content(&self) -> MailContent {
        let mut lines = vec![
            self.headline(),
            format!("Monitor: {}", self.monitor.name),
            format!("Target: {}", self.monitor.public_target()),
            format!("Status: {}", self.monitor.status.as_str()),
        ];

        if let Some(downtime) = self.downtime_label() {
            lines.push(format!("Down for: {downtime}"));
        }

        if !self.monitor.tag_list().is_empty() {
            lines.push(format!("Tags: {}", self.monitor.tag_list().join(", ")));
        }

        if let Some(description) = self.description() {
            lines.push(description.to_string());
        }

        if let Some(message) = self.message() {
            lines.push(format!("Detail: {message}"));
        }

        MailContent {
            subject: self.headline(),
            lines,
        }
    }

    pub fn webhook_payload(&self) -> Value {
        let mut payload = json!({
            "event": self.kind.as_str(),
            "headline": self.headline(),
            "monitor": {
                "id": self.monitor.id,
                "name": self.monitor.name,
                "description": self.monitor.description,
                "tags": self.monitor.tag_list(),
                "type": self.monitor.monitor_type.as_str(),
                "target": self.monitor.public_target(),
                "status": self.monitor.status.as_str(),
            },
            "result": {
                "success": self.result.success,
                "latency_ms": self.result.latency_ms,
                "http_status": self.result.http_status,
                "ip": self.result.resolved_ip,
                "message": self.result.message.as_deref().map(redact_credentials),
            },
        });

        if let Some(seconds) = self.reported_downtime() {
            payload["downtime_seconds"] = seconds.into();
        }

        payload
    }

    pub fn pager_duty_event(&self) -> PagerDutyEvent {
        let recovered = self.kind == AlertKind::Recovered;
        let mut summary = format!("{}: {}", self.headline(), self.monitor.name);
        let mut details = Map::new();
        let tags = self.monitor.tag_list();

        if let Some(message) = self.message() {
            summary.push_str(&format!(" — {message}"));
            details.insert("message".into(), message.into());
        }

        if let Some(status) = self.result.http_status {
            details.insert("http_status".into(), status.into());
        }

        if let Some(latency) = self.result.latency_ms {
            details.insert("latency_ms".into(), latency.into());
        }

        if let Some(ip) = self.result.resolved_ip.as_deref().filter(|ip| !ip.is_empty()) {
            details.insert("ip".into(), ip.into());
        }

        if !tags.is_empty() {
            details.insert("tags".into(), tags.join(", ").into());
        }

        if let Some(description) = self.description() {
            details.insert("description".into(), description.into());
        }

        if let Some(downtime) = self.downtime_label() {
            details.insert("downtime".into(), downtime.into());
        }

        PagerDutyEvent {
            action: if recovered { "resolve" } else { "trigger" }.into(),
            dedup_key: self.monitor.id.to_string(),
            summary,
            source: PagerDutyEvent::affected_system(&self.monitor.public_target()),
            severity: if recovered { "info" } else { "error" }.into(),
            component: Some(self.monitor.name.clone()),
            group: (!tags.is_empty()).then(|| tags.join(", ")),
            class: Some(self.monitor.monitor_type.as_str().into()),
            details,
            client_url: Some(self.monitor_url()),
        }
    }

    pub fn monitor_url(&self) -> String {
        laravel::url::to(&format!("/admin/monitors/{}", self.monitor.id))
    }

    fn message(&self) -> Option<String> {
        self.result
            .message
            .as_deref()
            .filter(|message| !message.is_empty())
            .map(redact_credentials)
    }

    fn description(&self) -> Option<&str> {
        self.monitor
            .description
            .as_deref()
            .filter(|description| !description.trim().is_empty())
    }
}

/// `45s`, `1m 30s`, `2h 5m`, or `1d 1h`. Seconds are dropped from an hour up.
pub fn format_downtime(seconds: i64) -> String {
    if seconds < 60 {
        return format!("{seconds}s");
    }

    let (days, hours, minutes, rest) = (
        seconds / 86_400,
        seconds % 86_400 / 3600,
        seconds % 3600 / 60,
        seconds % 60,
    );
    let rest = if days == 0 && hours == 0 { rest } else { 0 };

    [(days, "d"), (hours, "h"), (minutes, "m"), (rest, "s")]
        .into_iter()
        .filter(|(value, _)| *value > 0)
        .map(|(value, unit)| format!("{value}{unit}"))
        .collect::<Vec<_>>()
        .join(" ")
}
