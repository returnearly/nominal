use laravel::db::{self, FromRow};
use laravel::time::{SignedDuration, Timestamp};
use serde_json::{Map, Value, json};

use crate::enums::{AggregateGranularity, MonitorStatus};
use crate::models::{CheckAggregate, Monitor};

const LATENCY_THRESHOLDS_MS: [i64; 5] = [50, 200, 300, 500, 750];
const GREY: (&str, &str) = ("#9f9f9f", "lightgrey");

/// A badge window such as `24h` or `30d`: 1 to 2160 hours, or 1 to 90 days.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadgePeriod {
    pub key: String,
    pub seconds: i64,
}

impl BadgePeriod {
    pub const DEFAULT: &str = "24h";

    pub fn parse(value: Option<&str>) -> Option<Self> {
        let value = value.unwrap_or_default().trim().to_lowercase();
        let value = if value.is_empty() {
            Self::DEFAULT.to_string()
        } else {
            value
        };

        let (number, unit) = value.split_at(value.len().checked_sub(1)?);

        if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        let number: i64 = number.parse().unwrap_or(i64::MAX);

        match unit {
            "h" if (1..=24 * 90).contains(&number) => Some(Self {
                key: format!("{number}h"),
                seconds: number * 3_600,
            }),
            "d" if (1..=90).contains(&number) => Some(Self {
                key: format!("{number}d"),
                seconds: number * 86_400,
            }),
            _ => None,
        }
    }

    pub fn uses_aggregates(&self) -> bool {
        self.seconds > 3_600
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeKind {
    Status,
    Uptime,
    Latency,
}

impl BadgeKind {
    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "status" => Some(Self::Status),
            "uptime" => Some(Self::Uptime),
            "latency" => Some(Self::Latency),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorBadge {
    pub label: String,
    pub message: String,
    pub hex_color: &'static str,
    pub named_color: &'static str,
    pub data: Value,
}

impl MonitorBadge {
    fn new(
        label: impl Into<String>,
        message: impl Into<String>,
        (hex, named): (&'static str, &'static str),
        data: Value,
    ) -> Self {
        Self {
            label: label.into(),
            message: message.into(),
            hex_color: hex,
            named_color: named,
            data,
        }
    }

    /// The Shields.io endpoint schema, followed by the badge's raw data.
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("schemaVersion".into(), json!(1));
        out.insert("label".into(), json!(self.label));
        out.insert("message".into(), json!(self.message));
        out.insert("color".into(), json!(self.named_color));

        if let Value::Object(data) = &self.data {
            out.extend(data.clone());
        }

        Value::Object(out)
    }

    pub fn to_svg(&self) -> String {
        render_shields_badge(&self.label, &self.message, self.hex_color)
    }
}

/// `None` for an unknown kind or period, which the routes answer with a 404.
pub async fn build_monitor_badge(
    monitor: &Monitor,
    kind: BadgeKind,
    period: Option<&str>,
) -> laravel::Result<Option<MonitorBadge>> {
    if kind == BadgeKind::Status {
        return Ok(Some(status(monitor).await?));
    }

    let Some(period) = BadgePeriod::parse(period) else {
        return Ok(None);
    };
    let stats = window_stats(monitor, &period).await?;

    Ok(Some(match kind {
        BadgeKind::Uptime => uptime(&period, &stats),
        _ => latency(&period, &stats),
    }))
}

async fn status(monitor: &Monitor) -> laravel::Result<MonitorBadge> {
    let badge = |message, colors, status| MonitorBadge::new("status", message, colors, json!({ "status": status }));

    if !monitor.enabled {
        return Ok(badge("disabled", GREY, "disabled"));
    }

    Ok(match monitor.effective_status().await? {
        MonitorStatus::Up => badge("healthy", ("#40cc11", "brightgreen"), "up"),
        MonitorStatus::Down => badge("unhealthy", ("#c7130a", "red"), "down"),
        MonitorStatus::Pending => badge("pending", ("#ccb311", "yellow"), "pending"),
        MonitorStatus::Paused => badge("paused", GREY, "paused"),
        MonitorStatus::Maintenance => badge("maintenance", ("#7c83db", "blueviolet"), "maintenance"),
    })
}

#[allow(clippy::cast_precision_loss)]
fn uptime(period: &BadgePeriod, stats: &WindowStats) -> MonitorBadge {
    let label = format!("uptime {}", period.key);

    if stats.total == 0 {
        return MonitorBadge::new(
            label,
            "n/a",
            GREY,
            json!({ "uptime": null, "period": period.key, "samples": 0 }),
        );
    }

    let ratio = stats.up as f64 / stats.total as f64;
    let color = match ratio {
        r if r >= 0.975 => ("#40cc11", "brightgreen"),
        r if r >= 0.95 => ("#94cc11", "green"),
        r if r >= 0.9 => ("#ccd311", "yellowgreen"),
        r if r >= 0.8 => ("#ccb311", "yellow"),
        r if r >= 0.65 => ("#cc8111", "orange"),
        _ => ("#c7130a", "red"),
    };

    MonitorBadge::new(
        label,
        format!("{}%", trim_decimals(ratio * 100.0)),
        color,
        json!({
            "uptime": (ratio * 1_000_000.0).round() / 1_000_000.0,
            "period": period.key,
            "samples": stats.total,
        }),
    )
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn latency(period: &BadgePeriod, stats: &WindowStats) -> MonitorBadge {
    let label = format!("latency {}", period.key);

    if stats.latency_weight == 0 {
        return MonitorBadge::new(label, "n/a", GREY, json!({ "latency_ms": null, "period": period.key }));
    }

    let average = (stats.latency_sum / stats.latency_weight as f64).round() as i64;
    let colors = [
        ("#40cc11", "brightgreen"),
        ("#94cc11", "green"),
        ("#ccd311", "yellowgreen"),
        ("#ccb311", "yellow"),
        ("#cc8111", "orange"),
    ];
    let color = LATENCY_THRESHOLDS_MS
        .iter()
        .position(|threshold| average <= *threshold)
        .map_or(("#c7130a", "red"), |index| colors[index]);

    MonitorBadge::new(
        label,
        format_milliseconds(average),
        color,
        json!({ "latency_ms": average, "period": period.key }),
    )
}

#[derive(Debug, Default)]
struct WindowStats {
    up: i64,
    total: i64,
    latency_sum: f64,
    latency_weight: i64,
}

#[derive(Debug, FromRow)]
struct ResultRow {
    success: bool,
    latency_ms: Option<i32>,
}

/// Hourly rollups for whole past hours, then raw results from the current hour (or the whole
/// window when there are no rollups yet).
async fn window_stats(monitor: &Monitor, period: &BadgePeriod) -> laravel::Result<WindowStats> {
    let now = laravel::now().timestamp();
    let from = now - SignedDuration::from_secs(period.seconds);
    let mut stats = WindowStats::default();
    let mut results_from = from;

    if period.uses_aggregates() {
        let hour_start = start_of_hour(now);
        let aggregates = CheckAggregate::query()
            .filter(
                CheckAggregate::monitor_id.eq(monitor.id)
                    & CheckAggregate::probe_id.is_null()
                    & CheckAggregate::granularity.eq(AggregateGranularity::Hour)
                    & CheckAggregate::period_start.ge(start_of_hour(from))
                    & CheckAggregate::period_start.lt(hour_start),
            )
            .get()
            .await?;

        for aggregate in &aggregates {
            let count = i64::from(aggregate.up_count) + i64::from(aggregate.down_count);
            stats.up += i64::from(aggregate.up_count);
            stats.total += count;

            if let Some(average) = aggregate.avg_latency_ms
                && count > 0
            {
                #[allow(clippy::cast_precision_loss)]
                let weighted = f64::from(average) * count as f64;
                stats.latency_sum += weighted;
                stats.latency_weight += count;
            }
        }

        if !aggregates.is_empty() {
            results_from = hour_start;
        }
    }

    let monitor_id = monitor.id;
    let rows = db::query!(
        "SELECT success, latency_ms FROM check_results WHERE monitor_id = {monitor_id} AND checked_at >= {results_from}"
    )
    .select_as::<ResultRow>()
    .await?;

    for row in rows {
        stats.total += 1;
        stats.up += i64::from(row.success);

        if let Some(latency) = row.latency_ms {
            stats.latency_sum += f64::from(latency);
            stats.latency_weight += 1;
        }
    }

    Ok(stats)
}

fn start_of_hour(at: Timestamp) -> Timestamp {
    let second = at.as_second();

    Timestamp::from_second(second - second.rem_euclid(3_600)).unwrap_or(at)
}

/// PHP's `rtrim(rtrim(number_format($value, 2, '.', ''), '0'), '.')`.
fn trim_decimals(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let formatted = format!("{rounded:.2}");

    formatted.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[allow(clippy::cast_precision_loss)]
pub fn format_milliseconds(milliseconds: i64) -> String {
    if milliseconds.abs() < 1_000 {
        return format!("{milliseconds}ms");
    }

    format!("{}s", trim_decimals(milliseconds as f64 / 1_000.0))
}

/// A flat Shields.io-style badge.
pub fn render_shields_badge(label: &str, message: &str, color: &str) -> String {
    let label_width = text_width(label);
    let message_width = text_width(message);
    let width = label_width + message_width;
    let label_x = label_width * 5;
    let message_x = label_width * 10 + message_width * 5;
    let label_length = ((label_width - 10) * 10).max(0);
    let message_length = ((message_width - 10) * 10).max(0);
    let safe_label = escape(label);
    let safe_message = escape(message);
    let safe_color = escape(color);
    let title = escape(&format!("{label}: {message}"));

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="20" role="img" aria-label="{title}">
  <title>{title}</title>
  <linearGradient id="s" x2="0" y2="100%">
    <stop offset="0" stop-color="#bbb" stop-opacity=".1"/>
    <stop offset="1" stop-opacity=".1"/>
  </linearGradient>
  <clipPath id="r">
    <rect width="{width}" height="20" rx="3" fill="#fff"/>
  </clipPath>
  <g clip-path="url(#r)">
    <rect width="{label_width}" height="20" fill="#555"/>
    <rect x="{label_width}" width="{message_width}" height="20" fill="{safe_color}"/>
    <rect width="{width}" height="20" fill="url(#s)"/>
  </g>
  <g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" text-rendering="geometricPrecision" font-size="110">
    <text aria-hidden="true" x="{label_x}" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)" textLength="{label_length}">{safe_label}</text>
    <text x="{label_x}" y="140" transform="scale(.1)" fill="#fff" textLength="{label_length}">{safe_label}</text>
    <text aria-hidden="true" x="{message_x}" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)" textLength="{message_length}">{safe_message}</text>
    <text x="{message_x}" y="140" transform="scale(.1)" fill="#fff" textLength="{message_length}">{safe_message}</text>
  </g>
</svg>"##
    )
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn text_width(text: &str) -> i64 {
    (text.chars().count() as f64 * 6.6).ceil() as i64 + 10
}

/// `htmlspecialchars($value, ENT_QUOTES | ENT_XML1)`.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_periods() {
        assert_eq!(BadgePeriod::parse(None).unwrap().seconds, 86_400);
        assert_eq!(BadgePeriod::parse(Some(" 7D ")).unwrap().key, "7d");
        assert_eq!(BadgePeriod::parse(Some("2160h")).unwrap().seconds, 2160 * 3_600);
        assert!(BadgePeriod::parse(Some("2161h")).is_none());
        assert!(BadgePeriod::parse(Some("0d")).is_none());
        assert!(BadgePeriod::parse(Some("91d")).is_none());
        assert!(BadgePeriod::parse(Some("1w")).is_none());
        assert!(BadgePeriod::parse(Some("h")).is_none());
        assert!(!BadgePeriod::parse(Some("1h")).unwrap().uses_aggregates());
    }

    #[test]
    fn formats_like_php() {
        assert_eq!(trim_decimals(99.5), "99.5");
        assert_eq!(trim_decimals(100.0), "100");
        assert_eq!(trim_decimals(99.999), "100");
        assert_eq!(format_milliseconds(250), "250ms");
        assert_eq!(format_milliseconds(1_500), "1.5s");
        assert_eq!(format_milliseconds(2_000), "2s");
    }

    #[test]
    fn renders_an_escaped_svg() {
        let svg = render_shields_badge("status", "a<b", "#40cc11");

        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="20""#));
        assert!(svg.contains("aria-label=\"status: a&lt;b\""));
        assert!(
            svg.contains(r##"<text x="650" y="140" transform="scale(.1)" fill="#fff" textLength="200">a&lt;b</text>"##)
        );
        assert!(svg.ends_with("</svg>"));
    }
}
