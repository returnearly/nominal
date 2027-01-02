use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::time::SignedDuration;
use laravel::validation::InvalidInput;

use crate::actions::{LookupDomainExpiration, detect_domain_expiration_condition, dispatch_monitor_check};
use crate::conditions::ConditionEvaluator;
use crate::enums::{BodyEncoding, DnsQueryType, HttpMethod, IpFamily, MonitorStatus, MonitorType, StartTls};
use crate::models::{Monitor, MonitorCondition, Probe};

/// The fields to change on a monitor. `None` keeps the monitor's current value, or the default
/// for a new monitor.
#[derive(Debug, Clone, Default)]
pub struct MonitorInput {
    pub name: Option<String>,
    /// `Some(None)` clears the description.
    pub description: Option<Option<String>>,
    /// `Some(None)` clears the tags.
    pub tags: Option<Option<Vec<String>>>,
    pub monitor_type: Option<MonitorType>,
    pub enabled: Option<bool>,
    pub interval_seconds: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub ip_family: Option<IpFamily>,
    pub target: Option<String>,
    pub method: Option<HttpMethod>,
    pub request_headers: Option<BTreeMap<String, String>>,
    /// A blank value clears the body.
    pub request_body: Option<String>,
    pub request_body_encoding: Option<BodyEncoding>,
    /// A blank value clears the name.
    pub dns_query_name: Option<String>,
    pub dns_query_type: Option<DnsQueryType>,
    /// `Some(None)` clears the slug.
    pub heartbeat_slug: Option<Option<String>>,
    pub heartbeat_slug_enabled: Option<bool>,
    pub heartbeat_grace_seconds: Option<i32>,
    pub follow_redirects: Option<bool>,
    pub verify_tls: Option<bool>,
    pub starttls: Option<StartTls>,
    pub proxy_url: Option<String>,
    pub retention_days: Option<i32>,
    /// `Some(None)` resets the conditions to the type's defaults.
    pub conditions: Option<Option<Vec<String>>>,
    /// `Some(None)` resets the probes to the default probes.
    pub probe_ids: Option<Option<Vec<Uuid>>>,
}

pub const MAX_TAGS: usize = 32;
pub const MAX_TAG_LENGTH: usize = 64;
pub const MAX_HEARTBEAT_GRACE_SECONDS: i32 = 31_536_000;

/// Creates a monitor, or updates `monitor`, then replaces its conditions and probes when asked
/// (or when it has none) and queues a first check.
pub async fn save_monitor(input: MonitorInput, monitor: Option<Monitor>) -> laravel::Result<Monitor> {
    laravel::db::transaction(async |_| {
        let monitor = match monitor {
            Some(monitor) => Some(Monitor::lock(monitor.id).await?),
            None => None,
        };

        Box::pin(save(input, monitor)).await
    })
    .await
}

async fn save(input: MonitorInput, monitor: Option<Monitor>) -> laravel::Result<Monitor> {
    let existing = monitor.as_ref();
    let monitor_type = input
        .monitor_type
        .or(existing.map(|monitor| monitor.monitor_type))
        .unwrap_or(MonitorType::Http);
    let interval_seconds = input
        .interval_seconds
        .or(existing.map(|monitor| monitor.interval_seconds))
        .unwrap_or(60);

    let current_conditions = match existing {
        Some(monitor) => monitor.conditions().pluck(MonitorCondition::expression).await?,
        None => Vec::new(),
    };
    let expressions = match &input.conditions {
        Some(conditions) => conditions.clone().unwrap_or_default(),
        None => current_conditions.clone(),
    };

    if monitor_type.uses_outbound_probe()
        && let Some(Some(conditions)) = &input.conditions
    {
        validate_conditions(conditions, &current_conditions)?;
    }

    if monitor_type.supports_domain_expiration()
        && detect_domain_expiration_condition(&expressions)
        && interval_seconds < LookupDomainExpiration::MINIMUM_INTERVAL_SECONDS
    {
        return Err(InvalidInput::new()
            .with(
                "intervalSeconds",
                "The minimum interval for a monitor with a [DOMAIN_EXPIRATION] condition is 300s (5m).",
            )
            .into());
    }

    let Some(name) = input.name.or(existing.map(|monitor| monitor.name.clone())) else {
        return Err(InvalidInput::new().with("name", "The name field is required.").into());
    };

    let description = match input.description {
        Some(description) => description.as_deref().and_then(trimmed),
        None => existing.and_then(|monitor| monitor.description.as_deref().and_then(trimmed)),
    };
    let tags = match input.tags {
        Some(tags) => normalize_tags(&tags.unwrap_or_default()),
        None => existing.map(|monitor| monitor.tag_list().to_vec()).unwrap_or_default(),
    };
    let probes = monitor_type.uses_outbound_probe();
    // Stored as given so Terraform reads back what it wrote; checks cap it when they run.
    let timeout_seconds = if probes {
        input
            .timeout_seconds
            .or(existing.map(|monitor| monitor.timeout_seconds))
    } else {
        existing.map(|monitor| monitor.timeout_seconds)
    }
    .unwrap_or(10);
    let ip_family = if probes {
        input
            .ip_family
            .or(existing.map(|monitor| monitor.ip_family))
            .unwrap_or(IpFamily::Any)
    } else {
        IpFamily::Any
    };
    let method = monitor_type.uses_http_request().then(|| {
        input
            .method
            .or(existing.and_then(|monitor| monitor.method))
            .unwrap_or(if monitor_type.wraps_graphql_body() {
                HttpMethod::Post
            } else {
                HttpMethod::Get
            })
    });
    let request_headers = monitor_type.uses_request_headers().then(|| {
        let headers = input
            .request_headers
            .unwrap_or_else(|| existing.map(Monitor::headers).unwrap_or_default());

        encode_headers(&headers)
    });
    let request_body = if monitor_type.uses_request_body() {
        input
            .request_body
            .or(existing.and_then(|monitor| monitor.request_body.clone()))
            .filter(|body| !body.trim().is_empty())
    } else {
        None
    };
    let request_body_encoding = if monitor_type == MonitorType::Udp {
        input
            .request_body_encoding
            .or(existing.map(|monitor| monitor.request_body_encoding))
            .unwrap_or(BodyEncoding::Text)
    } else {
        BodyEncoding::Text
    };
    if let Some(body) = &request_body
        && let Err(message) = request_body_encoding.decode(body)
    {
        return Err(InvalidInput::new().with("requestBody", message).into());
    }
    let starttls = if monitor_type == MonitorType::Tls {
        input
            .starttls
            .or(existing.map(|monitor| monitor.starttls))
            .unwrap_or(StartTls::Auto)
    } else {
        StartTls::Auto
    };
    let dns_query_name = if monitor_type.uses_dns_query() {
        input
            .dns_query_name
            .or(existing.and_then(|monitor| monitor.dns_query_name.clone()))
            .as_deref()
            .and_then(trimmed)
    } else {
        None
    };
    let dns_query_type = monitor_type.uses_dns_query().then(|| {
        input
            .dns_query_type
            .or(existing.and_then(|monitor| monitor.dns_query_type))
            .unwrap_or(DnsQueryType::A)
    });

    let heartbeat = monitor_type == MonitorType::Heartbeat;
    let heartbeat_token = existing
        .and_then(|monitor| monitor.heartbeat_token.clone())
        .filter(|token| !token.is_empty());
    let heartbeat_token = if heartbeat {
        Some(heartbeat_token.unwrap_or_else(|| laravel::str::random(48)))
    } else {
        heartbeat_token
    };
    let heartbeat_slug = if heartbeat {
        match input.heartbeat_slug {
            Some(slug) => slug.as_deref().and_then(normalize_heartbeat_slug),
            None => existing.and_then(|monitor| monitor.heartbeat_slug.as_deref().and_then(normalize_heartbeat_slug)),
        }
    } else {
        None
    };
    let heartbeat_slug_enabled = heartbeat
        && input
            .heartbeat_slug_enabled
            .or(existing.map(|monitor| monitor.heartbeat_slug_enabled))
            .unwrap_or(false);

    if heartbeat_slug_enabled
        && let Some(message) =
            heartbeat_slug_validation_message(heartbeat_slug.as_deref(), existing.map(|monitor| monitor.id)).await?
    {
        return Err(InvalidInput::new().with("heartbeat_slug", message).into());
    }

    let heartbeat_grace_seconds = if heartbeat {
        input
            .heartbeat_grace_seconds
            .or(existing.map(|monitor| monitor.heartbeat_grace_seconds))
            .unwrap_or(0)
    } else {
        0
    };
    if !(0..=MAX_HEARTBEAT_GRACE_SECONDS).contains(&heartbeat_grace_seconds) {
        return Err(InvalidInput::new()
            .with(
                "heartbeatGraceSeconds",
                format!("The grace period must be between 0 and {MAX_HEARTBEAT_GRACE_SECONDS} seconds."),
            )
            .into());
    }

    let follow_redirects = !monitor_type.uses_http_request()
        || input
            .follow_redirects
            .or(existing.map(|monitor| monitor.follow_redirects))
            .unwrap_or(true);
    let verify_tls = !monitor_type.uses_verify_tls()
        || input
            .verify_tls
            .or(existing.map(|monitor| monitor.verify_tls))
            .unwrap_or(true);
    let proxy_url = if monitor_type.uses_proxy() {
        input
            .proxy_url
            .or(existing.and_then(|monitor| monitor.proxy_url.as_deref().cloned()))
            .as_deref()
            .and_then(trimmed)
    } else {
        None
    };
    let enabled = input
        .enabled
        .or(existing.map(|monitor| monitor.enabled))
        .unwrap_or(true);
    let retention_days = input
        .retention_days
        .or(existing.map(|monitor| monitor.retention_days))
        .unwrap_or(30);

    let mut monitor = match monitor {
        Some(mut monitor) => {
            let target = match (input.target.filter(|target| !target.is_empty()), &heartbeat_token) {
                (Some(target), _) => target,
                (None, Some(token)) if heartbeat && monitor.target.is_empty() => format!("/api/heartbeat/{token}"),
                (None, _) => monitor.target.clone(),
            };

            let rescheduled = heartbeat
                && monitor.monitor_type.is_heartbeat()
                && monitor.heartbeat_grace_seconds != heartbeat_grace_seconds;
            let next_check_at = match monitor.heartbeat_started_at.or(monitor.last_heartbeat_at) {
                Some(last) if rescheduled => {
                    let from = monitor.last_checked_at.map_or(last, |checked| checked.max(last));
                    let window = i64::from(interval_seconds) + i64::from(heartbeat_grace_seconds);
                    Some(from + SignedDuration::from_secs(window))
                }
                _ => monitor.next_check_at,
            };

            update!(monitor {
                next_check_at,
                name,
                description,
                tags: Some(Json(tags)),
                monitor_type,
                enabled,
                interval_seconds,
                timeout_seconds,
                ip_family,
                target,
                method,
                request_headers,
                request_body,
                request_body_encoding,
                dns_query_name,
                dns_query_type,
                heartbeat_token,
                heartbeat_slug,
                heartbeat_slug_enabled,
                heartbeat_grace_seconds,
                follow_redirects,
                verify_tls,
                starttls,
                proxy_url,
                retention_days,
            })
            .await?;

            monitor
        }
        None => {
            let now = laravel::now().timestamp();
            let target = match (input.target.filter(|target| !target.is_empty()), &heartbeat_token) {
                (Some(target), _) => target,
                (None, Some(token)) if heartbeat => format!("/api/heartbeat/{token}"),
                (None, _) => String::new(),
            };
            let next_check_at = if heartbeat {
                now + SignedDuration::from_secs(
                    i64::from(interval_seconds.max(10)) + i64::from(heartbeat_grace_seconds),
                )
            } else {
                now
            };

            create!(Monitor {
                name,
                description,
                tags: Some(Json(tags)),
                monitor_type,
                enabled,
                interval_seconds,
                timeout_seconds,
                ip_family,
                target,
                method,
                request_headers,
                request_body,
                request_body_encoding,
                dns_query_name,
                dns_query_type,
                heartbeat_token,
                heartbeat_slug,
                heartbeat_slug_enabled,
                heartbeat_grace_seconds,
                follow_redirects,
                verify_tls,
                starttls,
                proxy_url,
                retention_days,
                status: MonitorStatus::Pending,
                next_check_at,
            })
            .await?
        }
    };

    if heartbeat {
        MonitorCondition::query()
            .filter(MonitorCondition::monitor_id.eq(monitor.id))
            .delete()
            .await?;
        monitor.probes().sync(Vec::<Uuid>::new()).await?;
    } else {
        if input.conditions.is_some() || current_conditions.is_empty() {
            let expressions = input
                .conditions
                .flatten()
                .unwrap_or_else(|| default_condition_expressions(monitor_type));

            sync_conditions(&monitor, &expressions).await?;
        }

        let has_probes = monitor.probes().query().exists().await?;

        if input.probe_ids.is_some() || !has_probes {
            let probe_ids = match input.probe_ids.flatten() {
                Some(ids) => ids,
                None => Probe::query().filter(Probe::defaults()).pluck(Probe::id).await?,
            };

            monitor.probes().sync(probe_ids).await?;
        }
    }

    Box::pin(dispatch_monitor_check(&mut monitor, true)).await?;

    Ok(monitor)
}

/// Rejects expressions that could never be evaluated. Ones the monitor already stores are kept,
/// so an older monitor can still be saved unchanged.
fn validate_conditions(expressions: &[String], stored: &[String]) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    for (index, expression) in expressions.iter().enumerate() {
        let expression = expression.trim();

        if expression.is_empty() || stored.iter().any(|known| known.trim() == expression) {
            continue;
        }

        if let Err(error) = ConditionEvaluator::validate(expression) {
            errors.add(format!("conditions.{index}"), error.to_string());
        }
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

async fn sync_conditions(monitor: &Monitor, expressions: &[String]) -> laravel::Result<()> {
    MonitorCondition::query()
        .filter(MonitorCondition::monitor_id.eq(monitor.id))
        .delete()
        .await?;

    for (sort, expression) in expressions.iter().enumerate() {
        let expression = expression.trim();

        if expression.is_empty() {
            continue;
        }

        create!(MonitorCondition {
            monitor_id: monitor.id,
            expression,
            sort: i32::try_from(sort).unwrap_or(i32::MAX),
        })
        .await?;
    }

    Ok(())
}

/// The conditions a new monitor of `monitor_type` starts with.
pub fn default_condition_expressions(monitor_type: MonitorType) -> Vec<String> {
    let expressions: &[&str] = match monitor_type {
        MonitorType::Dns => &["[DNS_RCODE] == NOERROR"],
        MonitorType::Heartbeat => &[],
        MonitorType::Tls => &["[CONNECTED] == true", "[CERTIFICATE_EXPIRATION] > 48h"],
        MonitorType::Http | MonitorType::GraphQl => &["[STATUS] >= 200", "[STATUS] <= 299"],
        MonitorType::Ping
        | MonitorType::Tcp
        | MonitorType::Udp
        | MonitorType::WebSocket
        | MonitorType::Mysql
        | MonitorType::Redis
        | MonitorType::Postgres => &["[CONNECTED] == true", "[RESPONSE_TIME] < 50"],
    };

    expressions.iter().map(ToString::to_string).collect()
}

/// Trims tags and drops empty, overlong, and case-insensitive duplicate ones, keeping at most 32.
pub fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut normalized: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for tag in tags {
        let tag = tag.trim();

        if tag.is_empty() || tag.chars().count() > MAX_TAG_LENGTH {
            continue;
        }

        if !seen.insert(tag.to_lowercase()) {
            continue;
        }

        normalized.push(tag.to_string());

        if normalized.len() == MAX_TAGS {
            break;
        }
    }

    normalized
}

pub fn normalize_heartbeat_slug(slug: &str) -> Option<String> {
    let slug = slug.trim().to_lowercase();

    (!slug.is_empty()).then_some(slug)
}

/// Why a heartbeat slug can't be used, or `None` when it's free. Deleting a monitor frees its slug.
pub async fn heartbeat_slug_validation_message(
    slug: Option<&str>,
    ignore: Option<Uuid>,
) -> laravel::Result<Option<&'static str>> {
    let Some(slug) = slug else {
        return Ok(Some("A slug is required when slug URLs are enabled."));
    };

    if slug.len() > 64 || !is_kebab_slug(slug) {
        return Ok(Some("Use letters, numbers, and hyphens only."));
    }

    let mut taken = Monitor::heartbeat_slug.eq(slug);

    if let Some(ignore) = ignore {
        taken &= Monitor::id.ne(ignore);
    }

    if Monitor::query().filter(taken).exists().await?
        || Monitor::query()
            .filter(Monitor::heartbeat_token.eq(slug))
            .exists()
            .await?
    {
        return Ok(Some("That heartbeat slug is already in use."));
    }

    Ok(None)
}

/// `^[a-z0-9]+(?:-[a-z0-9]+)*$`
pub fn is_kebab_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

/// PHP encoded an empty header list as `[]`, which the monitor still reads back as no headers.
fn encode_headers(headers: &BTreeMap<String, String>) -> String {
    if headers.is_empty() {
        return "[]".into();
    }

    serde_json::to_string(headers).unwrap_or_else(|_| "[]".into())
}

fn trimmed(value: &str) -> Option<String> {
    let value = value.trim();

    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_tags_like_php() {
        let tags = vec![
            " api ".to_string(),
            "API".into(),
            String::new(),
            "x".repeat(65),
            "web".into(),
        ];

        assert_eq!(normalize_tags(&tags), vec!["api", "web"]);
    }

    #[test]
    fn checks_kebab_slugs() {
        assert!(is_kebab_slug("nightly-backup-2"));
        assert!(!is_kebab_slug("-nightly"));
        assert!(!is_kebab_slug("nightly--backup"));
        assert!(!is_kebab_slug("Nightly"));
    }
}
