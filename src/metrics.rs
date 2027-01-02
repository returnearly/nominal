use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use laravel::cache;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::checking::ProbeResult;
use crate::config::Nominal;
use crate::models::{Monitor, Probe};

const INDEX_KEY: &str = "nominal:metrics:index";

/// The cache has no "forever", so series live for ten years.
const FOREVER: Duration = Duration::from_secs(10 * 365 * 86_400);

pub type Labels = BTreeMap<&'static str, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeriesType {
    Counter,
    Gauge,
}

impl SeriesType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Gauge => "gauge",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SeriesMeta {
    #[serde(rename = "type")]
    series_type: SeriesType,
    name: String,
    labels: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub series_type: SeriesType,
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub value: serde_json::Number,
}

/// Counts results and tracks each monitor's last state per region for `/metrics`.
pub async fn record(monitor: &Monitor, probe: Option<&Probe>, result: &ProbeResult) -> laravel::Result<()> {
    let region = probe.map_or_else(|| "web".to_string(), |probe| probe.slug.clone());
    let labels = Labels::from([
        ("monitor", monitor.name.clone()),
        ("type", monitor.monitor_type.as_str().to_string()),
        ("region", region),
    ]);

    let mut with_success = labels.clone();
    with_success.insert("success", result.success.to_string());

    let mut series = vec![
        increment_value(&metric("results_total"), &with_success, 1).await?,
        gauge_value(&metric("monitor_up"), &labels, i64::from(result.success)).await?,
    ];

    if let Some(latency) = result.latency_ms {
        series.push(gauge_value(&metric("check_latency_ms"), &labels, latency).await?);
    }

    index(series).await
}

fn metric(name: &str) -> String {
    format!("{}{name}", Nominal::METRICS_PREFIX)
}

pub async fn increment(name: &str, labels: &Labels, by: i64) -> laravel::Result<()> {
    index(vec![increment_value(name, labels, by).await?]).await
}

pub async fn gauge(name: &str, labels: &Labels, value: impl Into<serde_json::Number>) -> laravel::Result<()> {
    index(vec![gauge_value(name, labels, value).await?]).await
}

type Entry = (String, SeriesMeta);

async fn increment_value(name: &str, labels: &Labels, by: i64) -> laravel::Result<Entry> {
    let key = series_key(SeriesType::Counter, name, labels);
    cache::increment_or_add(&key, by, FOREVER).await?;

    Ok((key, meta(SeriesType::Counter, name, labels)))
}

async fn gauge_value(name: &str, labels: &Labels, value: impl Into<serde_json::Number>) -> laravel::Result<Entry> {
    let key = series_key(SeriesType::Gauge, name, labels);
    cache::put(&key, Value::Number(value.into()), FOREVER).await?;

    Ok((key, meta(SeriesType::Gauge, name, labels)))
}

fn meta(series_type: SeriesType, name: &str, labels: &Labels) -> SeriesMeta {
    SeriesMeta {
        series_type,
        name: name.to_string(),
        labels: labels
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect(),
    }
}

async fn load_index() -> laravel::Result<BTreeMap<String, SeriesMeta>> {
    Ok(cache::get::<BTreeMap<String, SeriesMeta>>(INDEX_KEY)
        .await?
        .unwrap_or_default())
}

pub async fn all() -> laravel::Result<Vec<Series>> {
    let index = load_index().await?;
    let mut series = Vec::with_capacity(index.len());

    if index.is_empty() {
        return Ok(series);
    }

    let values = cache::many::<Value>(index.keys()).await?;

    for (meta, value) in index.into_values().zip(values) {
        let Some(value) = value else {
            continue;
        };

        series.push(Series {
            series_type: meta.series_type,
            name: meta.name,
            labels: meta.labels,
            value: numeric(&value),
        });
    }

    Ok(series)
}

pub async fn render_prometheus() -> laravel::Result<String> {
    Ok(render(all().await?))
}

pub fn render(series: Vec<Series>) -> String {
    let mut grouped: BTreeMap<String, Vec<Series>> = BTreeMap::new();

    for item in series {
        grouped.entry(item.name.clone()).or_default().push(item);
    }

    let mut out = String::new();

    for (name, items) in grouped {
        let kind = items[0].series_type.as_str();
        let _ = writeln!(out, "# HELP {name} Nominal {kind}.");
        let _ = writeln!(out, "# TYPE {name} {kind}");

        for item in items {
            let _ = writeln!(
                out,
                "{name}{} {}",
                format_labels(&item.labels),
                format_value(&item.value)
            );
        }
    }

    out
}

fn series_key(series_type: SeriesType, name: &str, labels: &Labels) -> String {
    let encoded = serde_json::to_string(labels).unwrap_or_default();
    let digest = hex::encode(Sha256::digest(encoded.as_bytes()));

    format!("nominal:metrics:{}:{name}:{digest}", series_type.as_str())
}

/// Checks in one process queue here, which is far cheaper than polling the shared cache lock.
static INDEX_WRITER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Only new series rewrite the index, under a lock so concurrent checks don't drop entries.
async fn index(entries: Vec<Entry>) -> laravel::Result<()> {
    let missing = |known: &BTreeMap<String, SeriesMeta>| entries.iter().any(|(key, _)| !known.contains_key(key));

    if !missing(&load_index().await?) {
        return Ok(());
    }

    let _writer = INDEX_WRITER.lock().await;

    cache::lock("nominal:metrics:index-lock", Duration::from_secs(10))?
        .block(Duration::from_secs(10))
        .get(async || {
            let mut index = load_index().await?;
            index.extend(entries);
            cache::put(INDEX_KEY, &index, FOREVER).await?;

            Ok(())
        })
        .await
}

fn numeric(value: &Value) -> serde_json::Number {
    match value {
        Value::Number(number) => number.clone(),
        Value::String(text) => text
            .parse::<i64>()
            .map(serde_json::Number::from)
            .ok()
            .or_else(|| text.parse::<f64>().ok().and_then(serde_json::Number::from_f64))
            .unwrap_or_else(|| 0.into()),
        _ => 0.into(),
    }
}

fn format_labels(labels: &BTreeMap<String, String>) -> String {
    if labels.is_empty() {
        return String::new();
    }

    let parts: Vec<String> = labels
        .iter()
        .map(|(name, value)| format!("{name}=\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();

    format!("{{{}}}", parts.join(","))
}

fn format_value(value: &serde_json::Number) -> String {
    if value.is_i64() || value.is_u64() {
        return value.to_string();
    }

    let formatted = format!("{:.6}", value.as_f64().unwrap_or_default());

    formatted.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_prometheus_text() {
        let series = vec![
            Series {
                series_type: SeriesType::Gauge,
                name: "nominal_monitor_up".into(),
                labels: BTreeMap::from([("type".into(), "http".into()), ("monitor".into(), "Say \"hi\"".into())]),
                value: 1.into(),
            },
            Series {
                series_type: SeriesType::Counter,
                name: "nominal_results_total".into(),
                labels: BTreeMap::new(),
                value: serde_json::Number::from_f64(2.5).unwrap(),
            },
        ];

        assert_eq!(
            render(series),
            "# HELP nominal_monitor_up Nominal gauge.\n\
             # TYPE nominal_monitor_up gauge\n\
             nominal_monitor_up{monitor=\"Say \\\"hi\\\"\",type=\"http\"} 1\n\
             # HELP nominal_results_total Nominal counter.\n\
             # TYPE nominal_results_total counter\n\
             nominal_results_total 2.5\n"
        );
    }
}
