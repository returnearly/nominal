use serde_json::{Map, Value};

use crate::enums::NotificationChannelType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Email,
    Url,
    Password,
    Text,
    Integer,
    Select(&'static [&'static str]),
}

/// One setting a notification channel type stores in its encrypted config.
#[derive(Debug, Clone, Copy)]
pub struct ChannelField {
    pub key: &'static str,
    /// The GraphQL and form name, `key` in camelCase.
    pub camel: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    pub aliases: &'static [&'static str],
    pub max_length: usize,
    pub required: bool,
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// Exactly 32 hexadecimal characters.
    pub hex32: bool,
}

const fn field(key: &'static str, camel: &'static str, label: &'static str, kind: FieldKind) -> ChannelField {
    ChannelField {
        key,
        camel,
        label,
        kind,
        aliases: &[],
        max_length: 255,
        required: true,
        min: None,
        max: None,
        hex32: false,
    }
}

const fn optional(field: ChannelField) -> ChannelField {
    ChannelField {
        required: false,
        ..field
    }
}

const fn webhook(
    key: &'static str,
    camel: &'static str,
    label: &'static str,
    alias: &'static [&'static str],
) -> ChannelField {
    ChannelField {
        aliases: alias,
        max_length: 2048,
        ..field(key, camel, label, FieldKind::Url)
    }
}

const MAIL: [ChannelField; 8] = [
    field("to", "to", "Recipient email", FieldKind::Email),
    optional(field("host", "host", "Mail host", FieldKind::Text)),
    ChannelField {
        min: Some(1),
        max: Some(65535),
        ..optional(field("port", "port", "Port", FieldKind::Integer))
    },
    optional(field("username", "username", "Username", FieldKind::Text)),
    optional(field("password", "password", "Password", FieldKind::Password)),
    optional(field(
        "encryption",
        "encryption",
        "Encryption",
        FieldKind::Select(&["tls", "ssl", "none"]),
    )),
    optional(field("from_address", "fromAddress", "From address", FieldKind::Email)),
    optional(field("from_name", "fromName", "From name", FieldKind::Text)),
];
const SLACK: [ChannelField; 1] = [webhook("webhook_url", "webhookUrl", "Webhook URL", &["url"])];
const WEBHOOK: [ChannelField; 1] = [webhook("url", "url", "Endpoint URL", &["webhook_url"])];
const PAGERDUTY: [ChannelField; 1] = [ChannelField {
    aliases: &["integration_key"],
    max_length: 32,
    hex32: true,
    ..field("routing_key", "routingKey", "Integration key", FieldKind::Password)
}];

pub fn channel_fields(channel_type: NotificationChannelType) -> &'static [ChannelField] {
    match channel_type {
        NotificationChannelType::Mail => &MAIL,
        NotificationChannelType::Slack | NotificationChannelType::MicrosoftTeams | NotificationChannelType::Discord => {
            &SLACK
        }
        NotificationChannelType::Webhook => &WEBHOOK,
        NotificationChannelType::Pagerduty => &PAGERDUTY,
        NotificationChannelType::Browser => &[],
    }
}

/// The GraphQL input field for a channel type, PHP's `Str::camel($type->value)`.
pub fn typed_input_field(channel_type: NotificationChannelType) -> &'static str {
    match channel_type {
        NotificationChannelType::Mail => "mail",
        NotificationChannelType::Slack => "slack",
        NotificationChannelType::MicrosoftTeams => "microsoftTeams",
        NotificationChannelType::Discord => "discord",
        NotificationChannelType::Webhook => "webhook",
        NotificationChannelType::Pagerduty => "pagerduty",
        NotificationChannelType::Browser => "webPush",
    }
}

/// Keeps the type's settings as trimmed, non-empty strings, reading aliases for missing keys.
pub fn normalize_config(channel_type: NotificationChannelType, config: &Map<String, Value>) -> Map<String, Value> {
    let mut normalized = Map::new();

    if channel_type == NotificationChannelType::Browser {
        for key in ["vapid_public_key", "vapid_private_key", "vapid_subject"] {
            if let Some(value) = config_value(config, key) {
                normalized.insert(key.into(), value.into());
            }
        }

        return normalized;
    }

    for field in channel_fields(channel_type) {
        let value = config_value(config, field.key)
            .or_else(|| field.aliases.iter().find_map(|alias| config_value(config, alias)));

        if let Some(value) = value {
            normalized.insert(field.key.into(), value.into());
        }
    }

    normalized
}

/// The first failed rule per field, keyed `config.{key}` as Laravel's validator reports them.
pub fn config_errors(channel_type: NotificationChannelType, config: &Map<String, Value>) -> Vec<(String, String)> {
    if channel_type == NotificationChannelType::Browser {
        return ["vapid_public_key", "vapid_private_key", "vapid_subject"]
            .into_iter()
            .filter(|key| config_value(config, key).is_none())
            .map(|key| {
                (
                    format!("config.{key}"),
                    format!("The {} field is required.", key.replace('_', " ")),
                )
            })
            .collect();
    }

    channel_fields(channel_type)
        .iter()
        .filter_map(|field| {
            field_error(field, config_value(config, field.key).as_deref())
                .map(|message| (format!("config.{}", field.key), message))
        })
        .collect()
}

fn field_error(field: &ChannelField, value: Option<&str>) -> Option<String> {
    let attribute = field.label.to_lowercase();

    let Some(value) = value else {
        return field.required.then(|| format!("The {attribute} field is required."));
    };

    let length = value.chars().count();
    let too_long = || {
        format!(
            "The {attribute} field must not be greater than {} characters.",
            field.max_length
        )
    };

    match field.kind {
        FieldKind::Email => {
            if !is_email(value) {
                return Some(format!("The {attribute} field must be a valid email address."));
            }

            if length > field.max_length {
                return Some(too_long());
            }
        }
        FieldKind::Url => {
            if !is_url(value) {
                return Some(format!("The {attribute} field must be a valid URL."));
            }

            if length > field.max_length {
                return Some(too_long());
            }
        }
        FieldKind::Password | FieldKind::Text => {
            if length > field.max_length {
                return Some(too_long());
            }
        }
        FieldKind::Integer => {
            let Ok(number) = value.parse::<i64>() else {
                return Some(format!("The {attribute} field must be an integer."));
            };

            if let Some(min) = field.min.filter(|min| number < *min) {
                return Some(format!("The {attribute} field must be at least {min}."));
            }

            if let Some(max) = field.max.filter(|max| number > *max) {
                return Some(format!("The {attribute} field must not be greater than {max}."));
            }
        }
        FieldKind::Select(options) => {
            if !options.contains(&value) {
                return Some(format!("The selected {attribute} is invalid."));
            }
        }
    }

    if field.hex32 && !(value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())) {
        return Some(format!("The {attribute} field format is invalid."));
    }

    None
}

/// PHP's `NotificationChannelConfig::string`: numbers become strings, other strings are trimmed.
fn config_value(config: &Map<String, Value>, key: &str) -> Option<String> {
    match config.get(key)? {
        Value::Number(number) => Some(number.to_string()),
        Value::String(value) => {
            let value = value.trim();

            (!value.is_empty()).then(|| value.to_string())
        }
        _ => None,
    }
}

pub fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.rsplit_once('@') else {
        return false;
    };

    !local.is_empty() && !domain.is_empty() && !value.chars().any(char::is_whitespace) && !domain.starts_with('.')
}

fn is_url(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| url.has_host() && !value.chars().any(char::is_whitespace))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn normalizes_aliases_and_numbers() {
        let config = json!({"url": " https://hooks.slack.com/x ", "extra": "dropped"});
        let normalized = normalize_config(NotificationChannelType::Slack, config.as_object().unwrap());

        assert_eq!(
            Value::Object(normalized),
            json!({"webhook_url": "https://hooks.slack.com/x"})
        );

        let config = json!({"to": "ops@example.com", "port": 587});
        let normalized = normalize_config(NotificationChannelType::Mail, config.as_object().unwrap());

        assert_eq!(
            Value::Object(normalized),
            json!({"to": "ops@example.com", "port": "587"})
        );
    }

    #[test]
    fn validates_fields_like_laravel() {
        let config = json!({"port": "70000", "encryption": "starttls"});
        let errors = config_errors(NotificationChannelType::Mail, config.as_object().unwrap());

        assert_eq!(
            errors,
            vec![
                ("config.to".into(), "The recipient email field is required.".into()),
                (
                    "config.port".into(),
                    "The port field must not be greater than 65535.".into()
                ),
                ("config.encryption".into(), "The selected encryption is invalid.".into()),
            ]
        );

        let config = json!({"routing_key": "nothex"});
        let errors = config_errors(NotificationChannelType::Pagerduty, config.as_object().unwrap());

        assert_eq!(errors[0].1, "The integration key field format is invalid.");
    }
}
