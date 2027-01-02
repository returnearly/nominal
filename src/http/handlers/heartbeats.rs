use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::receive_heartbeat;
use crate::enums::{HeartbeatSignal, MonitorStatus};
use crate::models::Monitor;

/// `GET|POST /api/heartbeat/{token}/{signal?}`: a ping from a cron job or worker, by its token or
/// enabled slug. `latency` (or `ping`) reports how long the job took, in milliseconds.
pub async fn store(
    Params((key, signal)): Params<(String, Option<String>)>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let signal = HeartbeatSignal::from_route(signal.as_deref());

    let (Some(signal), true) = (signal, is_heartbeat_key(&key)) else {
        return Err(laravel::abort(404));
    };

    let Some(mut monitor) = Monitor::find_heartbeat(&key).await? else {
        return Err(laravel::abort(404));
    };

    laravel::abort_unless(monitor.enabled, 404)?;

    if monitor.status == MonitorStatus::Paused {
        return Ok(Json(json!({ "ok": true, "paused": true })));
    }

    let latency = match input_integer(&request, "latency") {
        0 => input_integer(&request, "ping"),
        latency => latency,
    };

    let check = receive_heartbeat(&mut monitor, signal, (latency > 0).then_some(latency)).await?;

    Ok(Json(match check {
        None => json!({ "ok": true, "started": true }),
        Some(check) => json!({ "ok": true, "id": check.id, "success": check.success }),
    }))
}

/// `[A-Za-z0-9][A-Za-z0-9-]*`
fn is_heartbeat_key(key: &str) -> bool {
    key.bytes().next().is_some_and(|byte| byte.is_ascii_alphanumeric())
        && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Laravel's `$request->integer($key)`: the body's value, else the query string's, as PHP's
/// `intval` reads it, or zero.
fn input_integer(request: &Request, key: &str) -> i64 {
    body_value(request, key)
        .or_else(|| query_value(request, key))
        .map_or(0, |value| php_intval(&value))
}

fn body_value(request: &Request, key: &str) -> Option<String> {
    let bytes = request.content()?;
    let content_type = request.header("content-type").unwrap_or_default();

    if content_type.contains("json") {
        return match serde_json::from_slice::<Value>(bytes).ok()?.get(key)? {
            Value::String(value) => Some(value.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(true) => Some("1".into()),
            _ => None,
        };
    }

    url::form_urlencoded::parse(bytes)
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
}

fn query_value(request: &Request, key: &str) -> Option<String> {
    url::form_urlencoded::parse(request.uri().query()?.as_bytes())
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
}

fn php_intval(value: &str) -> i64 {
    let value = value.trim_start();
    let (sign, digits) = match value.as_bytes().first() {
        Some(b'-') => (-1, &value[1..]),
        Some(b'+') => (1, &value[1..]),
        _ => (1, value),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

    if digits.is_empty() {
        if let Ok(float) = value.parse::<f64>() {
            #[allow(clippy::cast_possible_truncation)]
            return float as i64;
        }

        return 0;
    }

    digits.parse::<i64>().map_or(i64::MAX, |number| sign * number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_integers_like_php() {
        assert_eq!(php_intval("125"), 125);
        assert_eq!(php_intval("12.7"), 12);
        assert_eq!(php_intval("abc"), 0);
        assert_eq!(php_intval("-4"), -4);
    }

    #[test]
    fn checks_heartbeat_keys() {
        assert!(is_heartbeat_key("nightly-backup"));
        assert!(!is_heartbeat_key("-nightly"));
        assert!(!is_heartbeat_key("night_ly"));
    }
}
