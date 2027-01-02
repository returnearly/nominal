use laravel::notification;
use laravel::notification::Selected;
use serde_json::{Value, json};

use super::channels::{ChannelMail, MailContent, PagerDuty, WebPush, WebPushPayload, Webhook};
use super::pager_duty::PagerDutyEvent;
use crate::enums::NotificationChannelType;
use crate::models::NotificationChannel;

const HEADLINE: &str = "Nominal: test notification";

/// A message that proves a channel's settings work.
pub struct ChannelTestNotification {
    pub channel: NotificationChannel,
}

#[notification]
impl ChannelTestNotification {
    #[via(ChannelMail)]
    fn email(&self, _channel: &NotificationChannel) -> MailContent {
        MailContent {
            subject: HEADLINE.into(),
            lines: vec![
                HEADLINE.into(),
                format!("Channel: {}", self.channel.name),
                "If you received this, the email channel is working.".into(),
            ],
        }
    }

    #[via(Webhook)]
    fn webhook(&self, channel: &NotificationChannel) -> Value {
        match channel.channel_type {
            NotificationChannelType::Discord => json!({ "content": self.text() }),
            NotificationChannelType::Webhook => json!({
                "event": "test",
                "headline": HEADLINE,
                "message": self.text(),
                "channel": {
                    "id": self.channel.id,
                    "name": self.channel.name,
                    "type": self.channel.channel_type.as_str(),
                },
            }),
            _ => json!({ "text": self.text() }),
        }
    }

    /// Opens an incident and resolves it right away.
    #[via(PagerDuty)]
    fn pager_duty(&self, _channel: &NotificationChannel) -> Vec<Value> {
        ["trigger", "resolve"]
            .into_iter()
            .map(|action| {
                PagerDutyEvent {
                    action: action.into(),
                    dedup_key: format!("nominal-test-{}", self.channel.id),
                    summary: format!("{HEADLINE}: {}", self.channel.name),
                    source: "nominal".into(),
                    severity: "info".into(),
                    component: Some("notification-channel-test".into()),
                    class: Some(self.channel.channel_type.as_str().into()),
                    ..PagerDutyEvent::default()
                }
                .to_json()
            })
            .collect()
    }

    #[via(WebPush)]
    fn web_push(&self, _channel: &NotificationChannel) -> WebPushPayload {
        WebPushPayload {
            title: HEADLINE.into(),
            body: self.text(),
            url: laravel::url::to("/admin"),
            require_devices: true,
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

impl ChannelTestNotification {
    fn text(&self) -> String {
        format!("{HEADLINE} ({})", self.channel.name)
    }
}
