mod channel_test;
mod channels;
mod fields;
mod monitor_alert;
mod pager_duty;
mod web_push;

use laravel::notification::Receives;
use laravel::str::Uuid;

pub use channel_test::ChannelTestNotification;
pub use channels::{ChannelMail, MailContent, MailRoute, PagerDuty, WebPush, WebPushPayload, Webhook};
pub use fields::{
    ChannelField, FieldKind, channel_fields, config_errors, is_email, normalize_config, typed_input_field,
};
pub use monitor_alert::{MonitorAlert, format_downtime};
pub use pager_duty::{PAGER_DUTY_ENDPOINT, PagerDutyEvent};
pub use web_push::{WebPushVapid, default_subject, send_web_push};

use crate::enums::NotificationChannelType;
use crate::models::NotificationChannel;

impl Receives<Webhook> for NotificationChannel {
    fn route(&self) -> Option<String> {
        match self.channel_type {
            NotificationChannelType::Webhook => self.config_string(&["url", "webhook_url"]),
            NotificationChannelType::Slack
            | NotificationChannelType::MicrosoftTeams
            | NotificationChannelType::Discord => self.config_string(&["webhook_url", "url"]),
            _ => None,
        }
    }
}

impl Receives<PagerDuty> for NotificationChannel {
    fn route(&self) -> Option<String> {
        match self.channel_type {
            NotificationChannelType::Pagerduty => self.config_string(&["routing_key", "integration_key"]),
            _ => None,
        }
    }
}

impl Receives<WebPush> for NotificationChannel {
    fn route(&self) -> Option<Uuid> {
        (self.channel_type == NotificationChannelType::Browser).then_some(self.id)
    }
}

impl Receives<ChannelMail> for NotificationChannel {
    fn route(&self) -> Option<MailRoute> {
        if self.channel_type != NotificationChannelType::Mail {
            return None;
        }

        let to: Vec<String> = self
            .config_string(&["to"])?
            .split(',')
            .map(str::trim)
            .filter(|address| !address.is_empty())
            .map(String::from)
            .collect();

        (!to.is_empty()).then_some(MailRoute {
            channel_id: self.id,
            to,
        })
    }
}
