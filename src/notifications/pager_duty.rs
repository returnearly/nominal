use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

pub const PAGER_DUTY_ENDPOINT: &str = "https://events.pagerduty.com/v2/enqueue";

static CREDENTIALS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^([a-z][a-z0-9+.-]*://)([^/@\s]+)@").expect("valid regex"));

/// A PagerDuty Events v2 event, without its routing key, which the channel adds when it sends.
#[derive(Debug, Clone, Default)]
pub struct PagerDutyEvent {
    pub action: String,
    pub dedup_key: String,
    pub summary: String,
    pub source: String,
    pub severity: String,
    pub component: Option<String>,
    pub group: Option<String>,
    pub class: Option<String>,
    pub details: Map<String, Value>,
    pub client_url: Option<String>,
}

impl PagerDutyEvent {
    pub fn to_json(&self) -> Value {
        let mut payload = Map::new();
        payload.insert("summary".into(), limit(&self.summary, 1024).into());
        payload.insert(
            "timestamp".into(),
            laravel::now().strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string().into(),
        );
        payload.insert("severity".into(), self.severity.clone().into());
        payload.insert("source".into(), limit(blank(&self.source, "nominal"), 1024).into());

        for (key, value) in [
            ("component", &self.component),
            ("group", &self.group),
            ("class", &self.class),
        ] {
            if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
                payload.insert(key.into(), limit(value, 255).into());
            }
        }

        let details = clean_details(&self.details);

        if !details.is_empty() {
            payload.insert("custom_details".into(), Value::Object(details));
        }

        let mut event = json!({
            "event_action": self.action,
            "dedup_key": self.dedup_key,
            "payload": payload,
        });

        if self.action == "trigger"
            && let Some(url) = self.client_url.as_deref().filter(|url| is_valid_url(url))
        {
            event["client"] = "Nominal".into();
            event["client_url"] = url.into();
            event["links"] = json!([{ "href": url, "text": "View in Nominal" }]);
        }

        event
    }

    /// The monitor's target with any `user:pass@` credentials removed, for the event's `source`.
    pub fn affected_system(target: &str) -> String {
        let target = target.trim();

        if target.is_empty() {
            return "nominal".into();
        }

        let stripped = CREDENTIALS.replace(target, "$1");

        if stripped.is_empty() {
            limit(target, 1024).into()
        } else {
            limit(&stripped, 1024).into()
        }
    }
}

pub fn is_valid_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| url.has_host())
}

fn clean_details(details: &Map<String, Value>) -> Map<String, Value> {
    details
        .iter()
        .filter_map(|(key, value)| match value {
            Value::Number(_) | Value::Bool(_) => Some((key.clone(), value.clone())),
            Value::String(text) if !text.is_empty() => Some((key.clone(), limit(text, 1024).into())),
            _ => None,
        })
        .collect()
}

fn blank<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    let value = value.trim();

    if value.is_empty() { fallback } else { value }
}

/// Cuts to at most `max` bytes without splitting a UTF-8 character, as PHP's `mb_strcut` does.
fn limit(value: &str, max: usize) -> &str {
    if value.len() <= max {
        return value;
    }

    let mut end = max;

    while !value.is_char_boundary(end) {
        end -= 1;
    }

    &value[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affected_system_strips_credentials() {
        assert_eq!(
            PagerDutyEvent::affected_system("postgres://user:secret@db.internal:5432/app"),
            "postgres://db.internal:5432/app"
        );
        assert_eq!(PagerDutyEvent::affected_system("  "), "nominal");
        assert_eq!(
            PagerDutyEvent::affected_system("https://example.com"),
            "https://example.com"
        );
    }

    #[test]
    fn limit_respects_character_boundaries() {
        assert_eq!(limit("héllo", 2), "h");
        assert_eq!(limit("hello", 10), "hello");
    }
}
