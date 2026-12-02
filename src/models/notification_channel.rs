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
}
