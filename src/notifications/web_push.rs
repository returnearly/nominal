use laravel::http::client;
use laravel::str::Uuid;
use serde_json::{Map, Value};
use web_push::{ContentEncoding, SubscriptionInfo, VapidSignatureBuilder, WebPushMessageBuilder, request_builder};

use crate::models::PushSubscription;

const TTL_SECONDS: u32 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebPushVapid {
    pub public_key: String,
    pub private_key: String,
    pub subject: String,
}

impl WebPushVapid {
    pub fn from_settings(settings: &Map<String, Value>) -> Option<Self> {
        let string = |key: &str| {
            settings
                .get(key)
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(String::from)
        };

        Some(Self {
            public_key: string("vapid_public_key")?,
            private_key: string("vapid_private_key")?,
            subject: string("vapid_subject").unwrap_or_else(default_subject),
        })
    }
}

/// `mailto:noreply@` the host of `APP_URL`, which push services contact about abuse.
pub fn default_subject() -> String {
    let app_url = laravel::url::to("/");

    match url::Url::parse(&app_url)
        .ok()
        .and_then(|url| url.host_str().map(String::from))
    {
        Some(host) if !host.is_empty() => format!("mailto:noreply@{host}"),
        _ => "mailto:noreply@localhost".into(),
    }
}

/// Pushes `payload` to each subscription and returns the IDs of those whose endpoint is gone.
///
/// Other failures are reported, so one broken browser doesn't stop the rest.
pub async fn send_web_push(vapid: &WebPushVapid, subscriptions: &[PushSubscription], payload: &[u8]) -> Vec<Uuid> {
    let mut gone = Vec::new();

    for subscription in subscriptions {
        match push(vapid, subscription, payload).await {
            Ok(Delivery::Sent) => {}
            Ok(Delivery::Gone) => gone.push(subscription.id),
            Err(error) => laravel::report(laravel::Error::msg(format!(
                "Web push failed for {}: {error}",
                subscription.endpoint
            ))),
        }
    }

    gone
}

enum Delivery {
    Sent,
    Gone,
}

async fn push(vapid: &WebPushVapid, subscription: &PushSubscription, payload: &[u8]) -> laravel::Result<Delivery> {
    let info = SubscriptionInfo::new(
        subscription.endpoint.as_str(),
        subscription.public_key.as_str(),
        subscription.auth_token.as_str(),
    );
    let mut signature = VapidSignatureBuilder::from_base64(&vapid.private_key, web_push::URL_SAFE_NO_PAD, &info)?;
    signature.add_claim("sub", vapid.subject.as_str());

    let encoding = match subscription.content_encoding.as_str() {
        "aesgcm" => ContentEncoding::AesGcm,
        _ => ContentEncoding::Aes128Gcm,
    };

    let mut message = WebPushMessageBuilder::new(&info);
    message.set_ttl(TTL_SECONDS);
    message.set_vapid_signature(signature.build()?);
    message.set_payload(encoding, payload);

    let request = request_builder::build_request::<Vec<u8>>(message.build()?);
    let mut pending = client::post(request.uri().to_string());

    for (name, value) in request.headers() {
        if matches!(name.as_str(), "content-type" | "content-length") {
            continue;
        }

        if let Ok(value) = value.to_str() {
            pending = pending.header(name.as_str(), value);
        }
    }

    let response = pending
        .body(request.into_body(), "application/octet-stream")
        .send()
        .await?;

    match response.status().as_u16() {
        404 | 410 => Ok(Delivery::Gone),
        _ if response.successful() => Ok(Delivery::Sent),
        status => Err(laravel::Error::msg(format!(
            "push service returned {status}: {}",
            response.text()
        ))),
    }
}
