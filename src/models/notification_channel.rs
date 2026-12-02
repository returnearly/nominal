use laravel::crypt::Encrypted;
use laravel::model::{BelongsToMany, HasMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::enums::NotificationChannelType;
use crate::models::{Monitor, MonitorNotificationChannel, PushSubscription};

#[model]
pub struct NotificationChannel {
    pub id: Uuid,
    pub name: String,
    #[column("type")]
    #[serde(rename = "type")]
    pub channel_type: NotificationChannelType,
    /// Encrypted JSON object of channel settings, as written by PHP's `AsEncryptedArrayObject`...
    #[serde(skip)]
    pub config: Encrypted<String>,
    #[default]
    pub minimum_open_seconds: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(filter = Monitor::deleted_at.is_null())]
    pub monitors: BelongsToMany<Monitor, MonitorNotificationChannel>,
    #[has_many]
    pub push_subscriptions: HasMany<PushSubscription>,
}

impl NotificationChannel {
    /// PHP encodes an empty config as `[]`, so anything but an object reads as no settings...
    pub fn settings(&self) -> serde_json::Map<String, serde_json::Value> {
        match serde_json::from_str(&self.config) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => serde_json::Map::new(),
        }
    }

    /// The first of `keys` that is set, as PHP's `??` would pick it, when it holds a non-empty string.
    pub fn config_string(&self, keys: &[&str]) -> Option<String> {
        let settings = self.settings();
        let value = keys
            .iter()
            .find_map(|key| settings.get(*key).filter(|value| !value.is_null()))?;

        value.as_str().filter(|value| !value.is_empty()).map(String::from)
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        match self.settings().remove(key)? {
            serde_json::Value::Null => None,
            serde_json::Value::String(value) => Some(value),
            value => Some(value.to_string()),
        }
    }

    /// A short, non-secret summary of where this channel delivers, matching PHP's
    /// `NotificationChannelConfig::destination`.
    pub fn destination(&self) -> Option<String> {
        match self.channel_type {
            NotificationChannelType::Mail => {
                let to = self.config_string(&["to"])?;
                match self.config_string(&["host"]) {
                    Some(host) => Some(format!("{to} via {host}")),
                    None => Some(to),
                }
            }
            NotificationChannelType::Pagerduty => self
                .config_string(&["routing_key", "integration_key"])
                .map(|_| "Routing key configured".into()),
            NotificationChannelType::Browser => {
                if self.config_string(&["vapid_public_key"]).is_some() {
                    Some("Browser push".into())
                } else {
                    None
                }
            }
            NotificationChannelType::Slack
            | NotificationChannelType::MicrosoftTeams
            | NotificationChannelType::Discord
            | NotificationChannelType::Webhook => {
                let url = self.config_string(&["webhook_url", "url"])?;
                Some(url_host(&url).unwrap_or(url))
            }
        }
    }
}

fn url_host(url: &str) -> Option<String> {
    let rest = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next()?.trim();
    (!host.is_empty()).then(|| host.to_string())
}
