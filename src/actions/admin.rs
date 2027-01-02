//! Actions only the admin interface uses.

use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::time::{SignedDuration, Timestamp};
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::enums::{AggregateGranularity, MonitorType, NotificationChannelType};
use crate::models::{CheckAggregate, Monitor, NotificationChannel, Probe, PushSubscription, User};
use crate::notifications::{ChannelTestNotification, WebPushVapid, config_errors, normalize_config};

/// Attaches a probe to every monitor that uses probes, and returns how many that is.
pub async fn apply_probe_to_monitors(probe: &Probe) -> laravel::Result<usize> {
    let ids = Monitor::query()
        .filter(Monitor::not_deleted() & Monitor::monitor_type.ne(MonitorType::Heartbeat))
        .pluck(Monitor::id)
        .await?;
    let count = ids.len();

    if count > 0 {
        probe.monitors().attach_missing(ids).await?;
    }

    Ok(count)
}

/// Sends a test message through a channel's saved settings right away.
pub async fn test_notification_channel(channel: &NotificationChannel) -> laravel::Result<()> {
    let config = normalize_config(channel.channel_type, &channel.settings());
    let errors = config_errors(channel.channel_type, &config);

    if !errors.is_empty() {
        return Err(errors
            .into_iter()
            .fold(InvalidInput::new(), |invalid, (field, message)| {
                invalid.with(field, message)
            })
            .into());
    }

    laravel::notification::to(channel)
        .send(ChannelTestNotification {
            channel: channel.clone(),
        })
        .await?;

    Ok(())
}

/// Replaces a browser channel's VAPID keys. Devices subscribed with the old keys are dropped.
pub async fn regenerate_browser_channel_keys(channel: &mut NotificationChannel) -> laravel::Result<()> {
    if channel.channel_type != NotificationChannelType::Browser {
        return Err(invalid("type", "Only browser channels have VAPID keys."));
    }

    let config = serde_json::Value::Object(WebPushVapid::generate(None).to_settings()).to_string();

    laravel::db::transaction(async |_| {
        channel.push_subscriptions().delete().await?;
        update!(channel { config }).await?;

        Ok(())
    })
    .await
}

/// What a browser's `PushSubscription` reports.
#[derive(Debug, Clone, Default)]
pub struct PushDeviceInput {
    pub endpoint: String,
    pub public_key: String,
    pub auth_token: String,
    pub content_encoding: Option<String>,
    pub user_agent: Option<String>,
}

/// Subscribes a browser to a channel, moving the subscription here when another channel had it.
pub async fn subscribe_push_device(
    channel: &NotificationChannel,
    input: PushDeviceInput,
    user: Option<&User>,
) -> laravel::Result<PushSubscription> {
    if channel.channel_type != NotificationChannelType::Browser {
        return Err(invalid("type", "Only browser channels accept push subscriptions."));
    }

    let endpoint = input.endpoint.trim().to_string();
    let public_key = input.public_key.trim().to_string();
    let auth_token = input.auth_token.trim().to_string();

    if endpoint.is_empty() || public_key.is_empty() || auth_token.is_empty() {
        return Err(invalid("subscription", "A valid push subscription is required."));
    }

    let content_encoding = input
        .content_encoding
        .as_deref()
        .map(str::trim)
        .filter(|encoding| !encoding.is_empty())
        .unwrap_or("aes128gcm")
        .to_string();
    let user_agent = input
        .user_agent
        .map(|agent| agent.chars().take(255).collect::<String>());
    let user_id = user.map(|user| user.id);
    let endpoint_hash = PushSubscription::hash_endpoint(&endpoint);

    if let Some(mut subscription) =
        PushSubscription::first_where(PushSubscription::endpoint_hash.eq(&endpoint_hash)).await?
    {
        update!(subscription {
            notification_channel_id: channel.id,
            user_id,
            endpoint,
            public_key,
            auth_token,
            content_encoding,
            user_agent,
        })
        .await?;

        return Ok(subscription);
    }

    create!(PushSubscription {
        notification_channel_id: channel.id,
        user_id,
        endpoint,
        endpoint_hash,
        public_key,
        auth_token,
        content_encoding,
        user_agent,
    })
    .await
}

/// Removes one of a channel's devices, named by its endpoint URL or its ID.
pub async fn unsubscribe_push_device(channel: &NotificationChannel, endpoint_or_id: &str) -> laravel::Result<()> {
    let condition = if endpoint_or_id.starts_with("http://") || endpoint_or_id.starts_with("https://") {
        PushSubscription::endpoint_hash.eq(PushSubscription::hash_endpoint(endpoint_or_id))
    } else if let Ok(id) = endpoint_or_id.parse::<Uuid>() {
        PushSubscription::id.eq(id)
    } else {
        return Ok(());
    };

    channel.push_subscriptions().filter(condition).delete().await?;

    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct TrendPoint {
    pub checked_at: Timestamp,
    pub latency_ms: Option<i32>,
    pub success: bool,
}

/// A monitor's hourly average latency over the last `hours`, oldest first.
pub async fn load_latency_trend(monitor_id: Uuid, hours: i64) -> laravel::Result<Vec<TrendPoint>> {
    let second = laravel::now().timestamp().as_second();
    let since = Timestamp::from_second(second - second.rem_euclid(3600))
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        - SignedDuration::from_hours(hours);

    let aggregates = CheckAggregate::query()
        .filter(
            CheckAggregate::monitor_id.eq(monitor_id)
                & CheckAggregate::probe_id.is_null()
                & CheckAggregate::granularity.eq(AggregateGranularity::Hour)
                & CheckAggregate::period_start.ge(since)
                & CheckAggregate::avg_latency_ms.is_not_null(),
        )
        .order_by(CheckAggregate::period_start.asc())
        .get()
        .await?;

    Ok(aggregates
        .into_iter()
        .map(|row| TrendPoint {
            checked_at: row.period_start,
            latency_ms: row.avg_latency_ms,
            success: row.down_count == 0,
        })
        .collect())
}

fn invalid(field: &str, message: &str) -> laravel::Error {
    InvalidInput::new().with(field, message).into()
}
