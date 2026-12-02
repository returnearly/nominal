use std::collections::{BTreeMap, BTreeSet};

use laravel::db::Condition;
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::time::{SignedDuration, Timestamp};

use crate::enums::AggregateGranularity;
use crate::models::{CheckAggregate, CheckResult};

const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

/// Rolls an hour of results into hourly aggregates for each monitor and probe, and for each
/// monitor across its probes, then refreshes the day aggregates those hours belong to. Returns how
/// many aggregate rows were written. Defaults to the previous hour, in UTC.
pub async fn rollup_check_aggregates(hour_start: Option<Timestamp>) -> laravel::Result<usize> {
    let period_start = floor(
        hour_start.unwrap_or_else(|| laravel::now().timestamp() - SignedDuration::from_secs(HOUR)),
        HOUR,
    );
    let period_end = period_start + SignedDuration::from_secs(HOUR);

    let results = CheckResult::query()
        .filter(CheckResult::checked_at.ge(period_start) & CheckResult::checked_at.lt(period_end))
        .get()
        .await?;

    let mut by_probe: BTreeMap<(Uuid, Option<Uuid>), Vec<&CheckResult>> = BTreeMap::new();
    let mut by_monitor: BTreeMap<Uuid, Vec<&CheckResult>> = BTreeMap::new();

    for result in &results {
        by_probe
            .entry((result.monitor_id, result.probe_id))
            .or_default()
            .push(result);
        by_monitor.entry(result.monitor_id).or_default().push(result);
    }

    let mut written = 0;
    let mut days = BTreeSet::new();

    for ((monitor_id, probe_id), results) in &by_probe {
        upsert_hour(*monitor_id, *probe_id, period_start, results).await?;
        days.insert((*monitor_id, *probe_id));
        written += 1;
    }

    for (monitor_id, results) in &by_monitor {
        upsert_hour(*monitor_id, None, period_start, results).await?;
        days.insert((*monitor_id, None));
        written += 1;
    }

    for (monitor_id, probe_id) in days {
        upsert_day(monitor_id, probe_id, period_start).await?;
        written += 1;
    }

    Ok(written)
}

async fn upsert_hour(
    monitor_id: Uuid,
    probe_id: Option<Uuid>,
    period_start: Timestamp,
    results: &[&CheckResult],
) -> laravel::Result<()> {
    let up = results.iter().filter(|result| result.success).count();
    let down = results.len() - up;
    let latencies: Vec<f64> = results
        .iter()
        .filter_map(|result| result.latency_ms)
        .map(f64::from)
        .collect();
    let avg_latency =
        (!latencies.is_empty()).then(|| round_to_i32(latencies.iter().sum::<f64>() / latencies.len() as f64));

    upsert(
        monitor_id,
        probe_id,
        period_start,
        AggregateGranularity::Hour,
        Counts {
            up: count_to_i32(up),
            down: count_to_i32(down),
            avg_latency,
        },
    )
    .await
}

async fn upsert_day(monitor_id: Uuid, probe_id: Option<Uuid>, hour_start: Timestamp) -> laravel::Result<()> {
    let day_start = floor(hour_start, DAY);
    let day_end = day_start + SignedDuration::from_secs(DAY);

    let hours = CheckAggregate::query()
        .filter(
            CheckAggregate::monitor_id.eq(monitor_id)
                & CheckAggregate::granularity.eq(AggregateGranularity::Hour)
                & CheckAggregate::period_start.ge(day_start)
                & CheckAggregate::period_start.lt(day_end)
                & probe_condition(probe_id),
        )
        .get()
        .await?;

    if hours.is_empty() {
        return Ok(());
    }

    let up: i64 = hours.iter().map(|hour| i64::from(hour.up_count)).sum();
    let down: i64 = hours.iter().map(|hour| i64::from(hour.down_count)).sum();
    let (weighted, samples) = hours
        .iter()
        .filter_map(|hour| {
            let samples = i64::from(hour.up_count) + i64::from(hour.down_count);

            hour.avg_latency_ms
                .map(|latency| (i64::from(latency) * samples, samples))
        })
        .fold((0_i64, 0_i64), |(weighted, total), (latency, samples)| {
            (weighted + latency, total + samples)
        });

    upsert(
        monitor_id,
        probe_id,
        day_start,
        AggregateGranularity::Day,
        Counts {
            up: i32::try_from(up).unwrap_or(i32::MAX),
            down: i32::try_from(down).unwrap_or(i32::MAX),
            avg_latency: (samples != 0).then(|| round_to_i32(weighted as f64 / samples as f64)),
        },
    )
    .await
}

struct Counts {
    up: i32,
    down: i32,
    avg_latency: Option<i32>,
}

/// The unique index includes the nullable `probe_id`, which databases treat as distinct when
/// null, so find the row first rather than relying on an upsert.
async fn upsert(
    monitor_id: Uuid,
    probe_id: Option<Uuid>,
    period_start: Timestamp,
    granularity: AggregateGranularity,
    counts: Counts,
) -> laravel::Result<()> {
    let existing = CheckAggregate::query()
        .filter(
            CheckAggregate::monitor_id.eq(monitor_id)
                & probe_condition(probe_id)
                & CheckAggregate::period_start.eq(period_start)
                & CheckAggregate::granularity.eq(granularity),
        )
        .first()
        .await?;

    match existing {
        Some(mut aggregate) => {
            update!(aggregate {
                up_count: counts.up,
                down_count: counts.down,
                avg_latency_ms: counts.avg_latency,
            })
            .await?;
        }
        None => {
            create!(CheckAggregate {
                monitor_id,
                probe_id,
                period_start,
                granularity,
                up_count: counts.up,
                down_count: counts.down,
                avg_latency_ms: counts.avg_latency,
            })
            .await?;
        }
    }

    Ok(())
}

fn probe_condition(probe_id: Option<Uuid>) -> Condition {
    match probe_id {
        Some(probe_id) => CheckAggregate::probe_id.eq(probe_id),
        None => CheckAggregate::probe_id.is_null(),
    }
}

fn floor(at: Timestamp, seconds: i64) -> Timestamp {
    let second = at.as_second();

    Timestamp::from_second(second - second.rem_euclid(seconds)).unwrap_or(at)
}

/// PHP's `round`, which rounds halves away from zero, as `f64::round` does.
fn round_to_i32(value: f64) -> i32 {
    value.round() as i32
}

fn count_to_i32(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
