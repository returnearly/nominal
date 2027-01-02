use laravel::http::client::{self, Error as ClientError, PendingRequest, reqwest};
use laravel::mail::{self, Address, Message};
use laravel::notification;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use laravel::view::{data, view};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::pager_duty::PAGER_DUTY_ENDPOINT;
use super::web_push::{WebPushVapid, send_web_push};
use crate::checking::ProxyConfig;
use crate::mail::{SmtpSettings, SmtpTransport};
use crate::models::{NotificationChannel, PushSubscription};

/// Posts a JSON body to a Slack, Microsoft Teams, Discord, or generic webhook URL.
#[derive(Clone, Copy)]
pub struct Webhook;

#[notification::channel(name = "nominal-webhook")]
impl Webhook {
    async fn send(url: String, body: Value) -> laravel::Result<()> {
        outbound(client::post(url).redact_url())
            .json(&body)
            .ensure_successful()
            .await?;

        Ok(())
    }
}

/// Sends PagerDuty Events v2 events with the channel's routing key.
#[derive(Clone, Copy)]
pub struct PagerDuty;

#[notification::channel(name = "nominal-pagerduty")]
impl PagerDuty {
    async fn send(routing_key: String, events: Vec<Value>) -> laravel::Result<()> {
        for mut event in events {
            event["routing_key"] = routing_key.clone().into();

            outbound(client::post(PAGER_DUTY_ENDPOINT))
                .json(&event)
                .retry(3, 200.milliseconds())
                .retry_when(|error, _| should_retry_pager_duty(error))
                .await?;
        }

        Ok(())
    }
}

fn should_retry_pager_duty(error: &ClientError) -> bool {
    match error {
        ClientError::Connection(_) => true,
        ClientError::Status(response) => matches!(response.status().as_u16(), 429 | 500 | 502 | 503 | 504),
        _ => false,
    }
}

/// The body of a browser push notification, which the service worker shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebPushPayload {
    pub title: String,
    pub body: String,
    pub url: String,
    /// Fail rather than skip when the channel has no subscribed devices, as a test send should.
    #[serde(default)]
    pub require_devices: bool,
}

/// Pushes to every browser subscribed to a channel, and forgets the subscriptions that are gone.
///
/// The route is the channel's ID, so the VAPID keys stay in the database rather than in a job.
#[derive(Clone, Copy)]
pub struct WebPush;

#[notification::channel(name = "nominal-web-push")]
impl WebPush {
    async fn send(channel_id: Uuid, payload: WebPushPayload) -> laravel::Result<()> {
        let channel = NotificationChannel::find_or_fail(channel_id).await?;

        let Some(vapid) = WebPushVapid::from_settings(&channel.settings()) else {
            return Err(laravel::Error::msg("Browser channel is missing VAPID keys."));
        };

        let subscriptions = channel.push_subscriptions().get().await?;

        if subscriptions.is_empty() {
            if payload.require_devices {
                return Err(laravel::Error::msg("No devices subscribed to this browser channel."));
            }

            return Ok(());
        }

        let body = serde_json::to_vec(&serde_json::json!({
            "title": payload.title,
            "body": payload.body,
            "url": payload.url,
        }))?;

        let gone = send_web_push(&vapid, &subscriptions, &body).await;

        if !gone.is_empty() {
            PushSubscription::query()
                .filter(PushSubscription::id.is_in(gone.clone()))
                .delete()
                .await?;

            tracing::info!(ids = ?gone, "Removed gone web push subscriptions");
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailRoute {
    pub channel_id: Uuid,
    pub to: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailContent {
    pub subject: String,
    pub lines: Vec<String>,
}

/// Emails a channel's `to` address, through the channel's own SMTP server when it has one, or the
/// application's default mailer otherwise.
///
/// The route carries the channel's ID rather than its SMTP settings, so the password stays in the
/// database rather than in a job.
#[derive(Clone, Copy)]
pub struct ChannelMail;

#[notification::channel(name = "nominal-channel-mail")]
impl ChannelMail {
    async fn send(route: MailRoute, content: MailContent) -> laravel::Result<()> {
        let channel = NotificationChannel::find_or_fail(route.channel_id).await?;
        let settings = channel.settings();
        let lines = content.lines;
        let mut message = Message::new()
            .subject(content.subject)
            .view(view("mail.channel-notification", data! { lines }));

        if let Some(from) = sender(&channel) {
            message = message.from(from);
        }

        match SmtpSettings::from_channel_config(&settings) {
            Some(smtp) => {
                let email = mail::render(message.to(route.to))?;
                SmtpTransport::new(smtp).deliver(&email).await?;
            }
            None => {
                mail::to(route.to).send(message).await?;
            }
        }

        Ok(())
    }
}

fn sender(channel: &NotificationChannel) -> Option<Address> {
    let address = channel.config_string(&["from_address"])?;
    let address = Address::new(address);

    Some(match channel.config_string(&["from_name"]) {
        Some(name) => address.with_name(name),
        None => address,
    })
}

/// A JSON request through the process-wide outbound proxy, as PHP's `OutboundHttp::json` sends.
fn outbound(request: PendingRequest) -> PendingRequest {
    let request = request.accept_json();
    let config = ProxyConfig::from_env();
    let (http, https) = config.resolved();

    if http.is_none() && https.is_none() {
        return request;
    }

    request.configure_transport(move |mut transport| {
        let no_proxy = || reqwest::NoProxy::from_string(&config.no.join(","));

        if let Some(proxy) = http.as_deref().and_then(|url| reqwest::Proxy::http(url).ok()) {
            transport = transport.proxy(proxy.no_proxy(no_proxy()));
        }

        if let Some(proxy) = https.as_deref().and_then(|url| reqwest::Proxy::https(url).ok()) {
            transport = transport.proxy(proxy.no_proxy(no_proxy()));
        }

        transport
    })
}
