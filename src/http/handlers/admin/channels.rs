use std::collections::BTreeMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, ValidRequest};
use serde::Serialize;
use serde_json::{Map, Value};

use super::list::{ListQuery, Selection, both, deleted};
use super::{FormErrors, PER_PAGE, api_managed, ensure_writable, toast, toast_error};
use crate::actions::{
    NotificationChannelInput, PushDeviceInput, regenerate_browser_channel_keys, save_notification_channel,
    subscribe_push_device, test_notification_channel, unsubscribe_push_device,
};
use crate::enums::NotificationChannelType;
use crate::models::{NotificationChannel, PushSubscription, User};
use crate::notifications::{FieldKind, channel_fields, normalize_config};

#[derive(Serialize)]
struct ChannelRow {
    id: Uuid,
    name: String,
    type_label: &'static str,
    color: &'static str,
    destination: Option<String>,
    monitor_count: u64,
    updated_at: Timestamp,
}

pub async fn index(Query(filters): Query<ListQuery>) -> laravel::Result<Page> {
    let sort = filters.sort(&["name", "updated_at"], ("name", false));

    let channels = NotificationChannel::query()
        .with_count(NotificationChannel::monitors)
        .filter(filters.search().map(|q| NotificationChannel::name.contains(q)))
        .order_by(sort.order(match sort.column {
            "updated_at" => both!(NotificationChannel::updated_at),
            _ => both!(NotificationChannel::name),
        }))
        .order_by(sort.order(both!(NotificationChannel::id)))
        .paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(|channel| ChannelRow {
            id: channel.id,
            type_label: channel.channel_type.label(),
            color: channel.channel_type.color(),
            destination: channel.destination(),
            monitor_count: channel.monitors.count(),
            updated_at: channel.updated_at,
            name: channel.name,
        });

    Ok(inertia::render("Channels/Index", props! { channels, filters }))
}

#[derive(Serialize)]
struct ChannelForm {
    id: Option<Uuid>,
    name: String,
    #[serde(rename = "type")]
    channel_type: NotificationChannelType,
    minimum_open_seconds: i32,
    config: Map<String, Value>,
}

#[derive(Serialize)]
struct FieldInfo {
    key: &'static str,
    label: &'static str,
    kind: &'static str,
    options: &'static [&'static str],
    required: bool,
}

#[derive(Serialize)]
struct TypeInfo {
    value: NotificationChannelType,
    label: &'static str,
    fields: Vec<FieldInfo>,
}

#[derive(Serialize)]
struct Device {
    id: Uuid,
    endpoint_hash: String,
    user: Option<String>,
    user_agent: Option<String>,
    created_at: Timestamp,
}

#[derive(Serialize)]
struct Push {
    public_key: Option<String>,
    devices: Vec<Device>,
}

pub async fn create() -> laravel::Result<Page> {
    ensure_writable()?;

    Ok(form_page(
        ChannelForm {
            id: None,
            name: String::new(),
            channel_type: NotificationChannelType::Mail,
            minimum_open_seconds: 0,
            config: Map::new(),
        },
        None,
    ))
}

pub async fn edit(notification_channel: NotificationChannel) -> laravel::Result<Page> {
    let channel = notification_channel;
    let mut config = normalize_config(channel.channel_type, &channel.settings());
    let mut push = None;

    if channel.channel_type == NotificationChannelType::Browser {
        config = Map::new();
        let devices = channel
            .push_subscriptions()
            .with(PushSubscription::user)
            .order_by(PushSubscription::created_at.desc())
            .get()
            .await?
            .into_iter()
            .map(|device| Device {
                id: device.id,
                user: device.user.as_ref().map(|user| user.email.clone()),
                endpoint_hash: device.endpoint_hash,
                user_agent: device.user_agent,
                created_at: device.created_at,
            })
            .collect();

        push = Some(Push {
            public_key: channel.config_string(&["vapid_public_key"]),
            devices,
        });
    }

    Ok(form_page(
        ChannelForm {
            id: Some(channel.id),
            name: channel.name,
            channel_type: channel.channel_type,
            minimum_open_seconds: channel.minimum_open_seconds,
            config,
        },
        push,
    ))
}

fn form_page(channel: ChannelForm, push: Option<Push>) -> Page {
    let types: Vec<TypeInfo> = NotificationChannelType::ALL
        .into_iter()
        .map(|kind| TypeInfo {
            value: kind,
            label: kind.label(),
            fields: channel_fields(kind)
                .iter()
                .map(|field| FieldInfo {
                    key: field.key,
                    label: field.label,
                    kind: match field.kind {
                        FieldKind::Email => "email",
                        FieldKind::Url => "url",
                        FieldKind::Password => "password",
                        FieldKind::Text => "text",
                        FieldKind::Integer => "number",
                        FieldKind::Select(_) => "select",
                    },
                    options: match field.kind {
                        FieldKind::Select(options) => options,
                        _ => &[],
                    },
                    required: field.required,
                })
                .collect(),
        })
        .collect();

    inertia::render(
        "Channels/Form",
        props! { channel, push, types, readOnly => api_managed() },
    )
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreChannel {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, label = "type")]
    #[serde(rename = "type")]
    channel_type: NotificationChannelType,
    #[validate(min_value(0), max_value(86_400), label = "minimum open time")]
    minimum_open_seconds: Option<i64>,
    #[serde(default)]
    config: BTreeMap<String, Option<String>>,
}

impl StoreChannel {
    async fn save(self, channel: Option<NotificationChannel>) -> laravel::Result<NotificationChannel> {
        // Browser keys are always generated here.
        let config = if self.channel_type == NotificationChannelType::Browser {
            Map::new()
        } else {
            self.config
                .into_iter()
                .filter_map(|(key, value)| Some((key, Value::String(value?))))
                .collect()
        };

        save_notification_channel(
            NotificationChannelInput {
                name: Some(self.name),
                channel_type: Some(self.channel_type),
                minimum_open_seconds: Some(self.minimum_open_seconds.unwrap_or(0)),
                typed: Vec::new(),
                config: Some(config),
            },
            channel,
        )
        .await
        .for_form()
    }
}

pub async fn store(Valid(form): Valid<StoreChannel>) -> laravel::Result<Redirect> {
    ensure_writable()?;
    let channel = form.save(None).await?;

    toast("Notification channel created.", redirect!(edit, &channel))
}

pub async fn update(
    notification_channel: NotificationChannel,
    Valid(form): Valid<StoreChannel>,
) -> laravel::Result<Redirect> {
    ensure_writable()?;
    let channel = form.save(Some(notification_channel)).await?;

    toast("Notification channel saved.", redirect!(edit, &channel))
}

pub async fn destroy(notification_channel: NotificationChannel) -> laravel::Result<Redirect> {
    ensure_writable()?;
    notification_channel.delete().await?;

    toast("Notification channel deleted.", redirect!(index))
}

pub async fn test(notification_channel: NotificationChannel) -> laravel::Result<Redirect> {
    match test_notification_channel(&notification_channel).await {
        Ok(()) => toast("Test notification sent.", Redirect::back()),
        Err(error) if error.downcast_ref::<InvalidInput>().is_some() => Err(error),
        Err(error) => toast_error(format!("The test notification failed: {error}"), Redirect::back()),
    }
}

pub async fn regenerate_keys(mut notification_channel: NotificationChannel) -> laravel::Result<Redirect> {
    regenerate_browser_channel_keys(&mut notification_channel).await?;

    toast("Keys regenerated. Devices need to subscribe again.", Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Subscribe {
    #[validate(required, url("https"), max_length(4096))]
    endpoint: String,
    #[validate(required, max_length(512))]
    public_key: String,
    #[validate(required, max_length(255))]
    auth_token: String,
}

pub async fn subscribe(
    Authenticated(user): Authenticated<User>,
    notification_channel: NotificationChannel,
    input: ValidRequest<Subscribe>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();

    subscribe_push_device(
        &notification_channel,
        PushDeviceInput {
            endpoint: form.endpoint,
            public_key: form.public_key,
            auth_token: form.auth_token,
            content_encoding: None,
            user_agent: request.header("user-agent").map(String::from),
        },
        Some(&user),
    )
    .await?;

    toast("This device will receive notifications.", Redirect::back())
}

pub async fn unsubscribe(
    notification_channel: NotificationChannel,
    Params((_, device)): Params<(Uuid, Uuid)>,
) -> laravel::Result<Redirect> {
    unsubscribe_push_device(&notification_channel, &device.to_string()).await?;

    toast("Device removed.", Redirect::back())
}

pub async fn destroy_many(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
    ensure_writable()?;
    let count = NotificationChannel::query()
        .filter(NotificationChannel::id.is_in(selection.ids))
        .delete()
        .await?;

    deleted(count, "channel", "channels")
}
