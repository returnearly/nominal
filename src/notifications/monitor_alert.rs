use laravel::notification;
use laravel::notification::Selected;
use serde_json::{Map, Value, json};

use super::channels::{ChannelMail, MailContent, PagerDuty, WebPush, WebPushPayload, Webhook};
use super::pager_duty::PagerDutyEvent;
use crate::checking::ProbeResult;
use crate::enums::{AlertKind, NotificationChannelType};
use crate::models::{Monitor, NotificationChannel};

pub struct MonitorAlert {
    pub monitor: Monitor,
    pub result: ProbeResult,
    pub kind: AlertKind,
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
            title: self.headline().into(),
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
    pub fn headline(&self) -> &'static str {
        match self.kind {
            AlertKind::Down => "Nominal: monitor is down",
            AlertKind::Recovered => "Nominal: monitor recovered",
            AlertKind::Reminder => "Nominal: monitor is still down",
        }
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
            self.monitor.target
        )
    }

    pub fn mail_content(&self) -> MailContent {
        let mut lines = vec![
            self.headline().to_string(),
            format!("Monitor: {}", self.monitor.name),
            format!("Target: {}", self.monitor.target),
            format!("Status: {}", self.monitor.status.as_str()),
        ];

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
            subject: self.headline().into(),
            lines,
        }
    }

    pub fn webhook_payload(&self) -> Value {
        json!({
            "event": self.kind.as_str(),
            "headline": self.headline(),
            "monitor": {
                "id": self.monitor.id,
                "name": self.monitor.name,
                "description": self.monitor.description,
                "tags": self.monitor.tag_list(),
                "type": self.monitor.monitor_type.as_str(),
                "target": self.monitor.target,
                "status": self.monitor.status.as_str(),
            },
            "result": {
                "success": self.result.success,
                "latency_ms": self.result.latency_ms,
                "http_status": self.result.http_status,
                "ip": self.result.resolved_ip,
                "message": self.result.message,
            },
        })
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

        PagerDutyEvent {
            action: if recovered { "resolve" } else { "trigger" }.into(),
            dedup_key: self.monitor.id.to_string(),
            summary,
            source: PagerDutyEvent::affected_system(&self.monitor.display_target()),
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

    fn message(&self) -> Option<&str> {
        self.result.message.as_deref().filter(|message| !message.is_empty())
    }

    fn description(&self) -> Option<&str> {
        self.monitor
            .description
            .as_deref()
            .filter(|description| !description.trim().is_empty())
    }
}
