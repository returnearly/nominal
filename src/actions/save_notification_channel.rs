use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value};

use crate::actions::model_not_found;
use crate::enums::NotificationChannelType;
use crate::models::{Monitor, MonitorNotificationChannel, NotificationChannel, PushSubscription};
use crate::notifications::{WebPushVapid, config_errors, normalize_config, typed_input_field};

/// The fields to change on a notification channel. `None` keeps the current value.
#[derive(Debug, Clone, Default)]
pub struct NotificationChannelInput {
    pub name: Option<String>,
    pub channel_type: Option<NotificationChannelType>,
    pub minimum_open_seconds: Option<i64>,
    /// Typed settings by input field, such as `mail` or `slack`, with snake_case keys.
    pub typed: Vec<(&'static str, Map<String, Value>)>,
    /// Raw settings, as the admin form sends them.
    pub config: Option<Map<String, Value>>,
}

pub const MAX_MINIMUM_OPEN_SECONDS: i64 = 86_400;

/// Creates a notification channel, or updates `channel`, after normalizing and validating the
/// settings its type needs. Browser channels keep their VAPID keys, or get new ones.
pub async fn save_notification_channel(
    input: NotificationChannelInput,
    channel: Option<NotificationChannel>,
) -> laravel::Result<NotificationChannel> {
    let previous_type = channel.as_ref().map(|channel| channel.channel_type);
    let Some(channel_type) = input.channel_type.or(previous_type) else {
        return Err(InvalidInput::new().with("type", "The type field is required.").into());
    };

    let config = normalize_config(channel_type, &raw_config(channel_type, &input, channel.as_ref())?);
    let config = if channel_type == NotificationChannelType::Browser {
        browser_config(&config, channel.as_ref(), previous_type)
    } else {
        config
    };

    let errors = config_errors(channel_type, &config);

    if !errors.is_empty() {
        return Err(errors
            .into_iter()
            .fold(InvalidInput::new(), |invalid, (field, message)| {
                invalid.with(field, message)
            })
            .into());
    }

    let Some(name) = input.name.or(channel.as_ref().map(|channel| channel.name.clone())) else {
        return Err(InvalidInput::new().with("name", "The name field is required.").into());
    };

    let config = encode_config(&config);
    let minimum_open_seconds = input
        .minimum_open_seconds
        .map(|seconds| seconds.clamp(0, MAX_MINIMUM_OPEN_SECONDS))
        .map(|seconds| i32::try_from(seconds).unwrap_or(0));

    let channel = match channel {
        Some(mut channel) => {
            let minimum_open_seconds = minimum_open_seconds.unwrap_or(channel.minimum_open_seconds);

            update!(channel {
                name,
                channel_type,
                config,
                minimum_open_seconds,
            })
            .await?;

            channel
        }
        None => {
            create!(NotificationChannel {
                name,
                channel_type,
                config,
                minimum_open_seconds: minimum_open_seconds.unwrap_or(0),
            })
            .await?
        }
    };

    if previous_type == Some(NotificationChannelType::Browser) && channel_type != NotificationChannelType::Browser {
        PushSubscription::query()
            .filter(PushSubscription::notification_channel_id.eq(channel.id))
            .delete()
            .await?;
    }

    Ok(channel)
}

/// Attaches the given channels to a monitor with the default alerting thresholds, and detaches
/// the rest. Channels already attached keep their alerting state.
pub async fn sync_monitor_channels(monitor: &Monitor, channel_ids: &[Uuid]) -> laravel::Result<()> {
    let existing = monitor
        .notification_channels()
        .query()
        .pluck(NotificationChannel::id)
        .await?;

    for channel_id in channel_ids {
        if existing.contains(channel_id) {
            continue;
        }

        let Some(channel) = NotificationChannel::find(*channel_id).await? else {
            return Err(model_not_found("NotificationChannel", channel_id));
        };

        monitor
            .notification_channels()
            .attach((
                &channel,
                laravel::model::joined!(MonitorNotificationChannel {
                    failure_threshold: 3,
                    success_threshold: 2,
                    send_on_resolved: true,
                    triggered: false,
                }),
            ))
            .await?;
    }

    let removed: Vec<Uuid> = existing.into_iter().filter(|id| !channel_ids.contains(id)).collect();

    if !removed.is_empty() {
        monitor.notification_channels().detach(removed).await?;
    }

    Ok(())
}

fn raw_config(
    channel_type: NotificationChannelType,
    input: &NotificationChannelInput,
    channel: Option<&NotificationChannel>,
) -> laravel::Result<Map<String, Value>> {
    let existing = channel.filter(|channel| channel.channel_type == channel_type);
    let type_name = format!("{channel_type:?}");

    if channel_type == NotificationChannelType::Browser {
        if let Some((field, _)) = input.typed.first() {
            return Err(InvalidInput::new()
                .with(*field, "Only the browser input can be used when type is Browser.")
                .into());
        }

        return Ok(input
            .config
            .clone()
            .or_else(|| existing.map(NotificationChannel::settings))
            .unwrap_or_default());
    }

    let expected = typed_input_field(channel_type);

    if !input.typed.is_empty() {
        if let Some((field, _)) = input.typed.iter().find(|(field, _)| *field != expected) {
            return Err(InvalidInput::new()
                .with(
                    *field,
                    format!("The {field} input cannot be used when type is {type_name}."),
                )
                .into());
        }

        return Ok(input.typed[0].1.clone());
    }

    if let Some(config) = &input.config {
        return Ok(config.clone());
    }

    if let Some(channel) = existing {
        return Ok(channel.settings());
    }

    Err(InvalidInput::new()
        .with(
            expected,
            format!("The {expected} input is required when type is {type_name}."),
        )
        .into())
}

fn browser_config(
    config: &Map<String, Value>,
    channel: Option<&NotificationChannel>,
    previous_type: Option<NotificationChannelType>,
) -> Map<String, Value> {
    let was_browser = previous_type == Some(NotificationChannelType::Browser);
    let current = match (was_browser, channel) {
        (true, Some(channel)) => WebPushVapid::from_settings(&channel.settings()),
        _ => WebPushVapid::from_settings(config),
    };

    if let Some(current) = current
        && (was_browser || WebPushVapid::from_settings(config).is_some())
    {
        return current.to_settings();
    }

    let subject = config.get("vapid_subject").and_then(Value::as_str).map(String::from);

    WebPushVapid::generate(subject).to_settings()
}

/// PHP encoded an empty settings array as `[]`, which channels still read back as no settings.
fn encode_config(config: &Map<String, Value>) -> String {
    if config.is_empty() {
        return "[]".into();
    }

    Value::Object(config.clone()).to_string()
}
