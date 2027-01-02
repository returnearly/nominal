use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::{NotificationChannel, User};

#[model]
pub struct PushSubscription {
    pub id: Uuid,
    pub notification_channel_id: Uuid,
    pub user_id: Option<i64>,
    pub endpoint: String,
    pub endpoint_hash: String,
    #[serde(skip)]
    pub public_key: String,
    #[serde(skip)]
    pub auth_token: String,
    #[default]
    pub content_encoding: String,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub notification_channel: BelongsTo<NotificationChannel>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl PushSubscription {
    pub fn hash_endpoint(endpoint: &str) -> String {
        hex::encode(Sha256::digest(endpoint.as_bytes()))
    }
}
