use std::cmp::Ordering;
use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::str::Uuid;
use laravel::time::{SignedDuration, Timestamp};

use super::scheduled_reports::{midnight, utc_date};
use super::{resolve_scheduled_report_monitors, resolve_scheduled_report_period};
use crate::enums::AggregateGranularity;
use crate::models::{CheckAggregate, Monitor, ScheduledReport};
use crate::reports::{UptimeReportRow, UptimeReportSummary, date_label};

const DAY: i64 = 86_400;

/// Uptime, downtime, and outages for each of a report's monitors over the period a report sent
/// at `at` (default now) covers.
///
/// Whole days read their daily rollup. Today, and days without one, count raw results instead.
/// An outage is a failure right after a success, counting the last result before the period.
pub async fn compute_uptime_report(
    report: &ScheduledReport,
    at: Option<Timestamp>,
) -> laravel::Result<UptimeReportSummary> {
    let at = at.unwrap_or_else(|| laravel::now().timestamp());
    let window = resolve_scheduled_report_period(report, Some(at));
    let monitors = resolve_scheduled_report_monitors(report).await?;
    let seconds = window.seconds();

    if monitors.is_empty() {
        return Ok(UptimeReportSummary {
            starts_at: window.starts_at,
            ends_at: window.ends_at,
            uptime_percent: None,
            downtime_seconds: None,
            outages: 0,
            note: None,
            rows: Vec::new(),
        });
    }

    let ids: Vec<Uuid> = monitors.iter().map(|monitor| monitor.id).collect();
    let days = days(window.starts_at, window.ends_at);
    let today = midnight(utc_date(at));

    let aggregates = day_aggregates(&ids, window.starts_at, window.ends_at).await?;
    let results = results(&ids, window.starts_at, window.ends_at).await?;

    let mut rows = Vec::with_capacity(monitors.len());
    let (mut up, mut down, mut outages) = (0, 0, 0);

    for monitor in &monitors {
        let monitor_results = results.get(&monitor.id).map_or(&[][..], Vec::as_slice);
        let (monitor_up, monitor_down) = counts(aggregates.get(&monitor.id), monitor_results, &days, today);
        let previous = previous_success(monitor.id, window.starts_at).await?;
        let monitor_outages = count_outages(monitor_results, previous);

        outages += monitor_outages;
        up += monitor_up;
        down += monitor_down;

        rows.push(UptimeReportRow {
            name: monitor.name.clone(),
            uptime_percent: percent(monitor_up, monitor_down),
            downtime_seconds: downtime(monitor_up, monitor_down, seconds),
            outages: monitor_outages,
        });
    }

    rows.sort_by(|left, right| match (left.uptime_percent, right.uptime_percent) {
        (None, None) => natural_case_cmp(&left.name, &right.name),
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(l), Some(r)) => l
            .partial_cmp(&r)
            .unwrap_or(Ordering::Equal)
            .then_with(|| natural_case_cmp(&left.name, &right.name)),
    });

    Ok(UptimeReportSummary {
        starts_at: window.starts_at,
        ends_at: window.ends_at,
        uptime_percent: percent(up, down),
        downtime_seconds: downtime(up, down, seconds),
        outages,
        note: note(&monitors, window.starts_at, at),
        rows,
    })
}

struct ResultRow {
    checked_at: Timestamp,
    success: bool,
}

fn days(starts_at: Timestamp, ends_at: Timestamp) -> Vec<Timestamp> {
    let mut days = Vec::new();
    let mut cursor = midnight(utc_date(starts_at));

    while cursor < ends_at {
        days.push(cursor);
        cursor += SignedDuration::from_secs(DAY);
    }

    days
}

async fn day_aggregates(
    ids: &[Uuid],
    starts_at: Timestamp,
    ends_at: Timestamp,
) -> laravel::Result<HashMap<Uuid, HashMap<Timestamp, (i64, i64)>>> {
    let rows = CheckAggregate::query()
        .filter(
            CheckAggregate::monitor_id.is_in(ids.to_vec())
                & CheckAggregate::probe_id.is_null()
                & CheckAggregate::granularity.eq(AggregateGranularity::Day)
                & CheckAggregate::period_start.ge(starts_at)
                & CheckAggregate::period_start.lt(ends_at),
        )
        .get()
        .await?;

    let mut aggregates: HashMap<Uuid, HashMap<Timestamp, (i64, i64)>> = HashMap::new();

    for row in rows {
        aggregates
            .entry(row.monitor_id)
            .or_default()
            .entry(midnight(utc_date(row.period_start)))
            .or_insert((i64::from(row.up_count), i64::from(row.down_count)));
    }

    Ok(aggregates)
}

/// Only the columns the report reads, since a month of results can be large.
async fn results(
    ids: &[Uuid],
    starts_at: Timestamp,
    ends_at: Timestamp,
) -> laravel::Result<HashMap<Uuid, Vec<ResultRow>>> {
    let rows = db::table("check_results")
        .select(["monitor_id", "checked_at", "success"])
        .filter(col("monitor_id").is_in(ids.to_vec()) & col("checked_at").ge(starts_at) & col("checked_at").lt(ends_at))
        .order_by("checked_at")
        .order_by("id")
        .get::<(Uuid, Timestamp, bool)>()
        .await?;

    let mut results: HashMap<Uuid, Vec<ResultRow>> = HashMap::new();

    for (monitor_id, checked_at, success) in rows {
        results
            .entry(monitor_id)
            .or_default()
            .push(ResultRow { checked_at, success });
    }

    Ok(results)
}

async fn previous_success(monitor_id: Uuid, starts_at: Timestamp) -> laravel::Result<Option<bool>> {
    db::table("check_results")
        .select(["success"])
        .filter(col("monitor_id").eq(monitor_id) & col("checked_at").lt(starts_at))
        .order_by(col("checked_at").desc())
        .order_by(col("id").desc())
        .first::<bool>()
        .await
}

fn counts(
    aggregates: Option<&HashMap<Timestamp, (i64, i64)>>,
    results: &[ResultRow],
    days: &[Timestamp],
    today: Timestamp,
) -> (i64, i64) {
    let (mut up, mut down) = (0, 0);

    for &day in days {
        if day != today
            && let Some((day_up, day_down)) = aggregates.and_then(|aggregates| aggregates.get(&day))
        {
            up += day_up;
            down += day_down;

            continue;
        }

        let day_end = day + SignedDuration::from_secs(DAY);

        for result in results
            .iter()
            .filter(|result| result.checked_at >= day && result.checked_at < day_end)
        {
            if result.success {
                up += 1;
            } else {
                down += 1;
            }
        }
    }

    (up, down)
}

fn count_outages(results: &[ResultRow], mut previous: Option<bool>) -> i64 {
    let mut outages = 0;

    for result in results {
        if !result.success && previous == Some(true) {
            outages += 1;
        }

        previous = Some(result.success);
    }

    outages
}

fn percent(up: i64, down: i64) -> Option<f64> {
    let total = up + down;

    (total != 0).then(|| (100.0 * up as f64 / total as f64 * 10_000.0).round() / 10_000.0)
}

fn downtime(up: i64, down: i64, seconds: i64) -> Option<i64> {
    let total = up + down;

    (total != 0).then(|| (down as f64 / total as f64 * seconds as f64).round() as i64)
}

/// Says when raw results start when a monitor's retention pruned part of the period. Uptime
/// still comes from daily aggregates, but outages are counted from raw results.
fn note(monitors: &[Monitor], starts_at: Timestamp, at: Timestamp) -> Option<String> {
    let cutoff = monitors
        .iter()
        .map(|monitor| at - SignedDuration::from_secs(i64::from(monitor.retention_days) * DAY))
        .filter(|cutoff| *cutoff > starts_at)
        .max()?;

    Some(format!(
        "Outages are counted from {}; earlier checks were pruned.",
        date_label(cutoff)
    ))
}

/// PHP's `strnatcasecmp`: case-insensitive, with runs of digits compared as numbers.
fn natural_case_cmp(left: &str, right: &str) -> Ordering {
    let (left, right) = (left.to_lowercase(), right.to_lowercase());
    let (mut left, mut right) = (left.chars().peekable(), right.chars().peekable());

    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(l), Some(r)) if l.is_ascii_digit() && r.is_ascii_digit() => {
                let take = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut digits = String::new();

                    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(c);
                        chars.next();
                    }

                    digits.trim_start_matches('0').to_string()
                };
                let (l, r) = (take(&mut left), take(&mut right));
                let ordering = l.len().cmp(&r.len()).then_with(|| l.cmp(&r));

                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
            (Some(l), Some(r)) => {
                let ordering = l.cmp(&r);

                if ordering != Ordering::Equal {
                    return ordering;
                }

                left.next();
                right.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_compares_numbers_by_value() {
        assert_eq!(natural_case_cmp("api 2", "API 10"), Ordering::Less);
        assert_eq!(natural_case_cmp("Beta", "alpha"), Ordering::Greater);
        assert_eq!(natural_case_cmp("web", "WEB"), Ordering::Equal);
    }

    #[test]
    fn percent_and_downtime_round_like_php() {
        assert_eq!(percent(2, 1), Some(66.6667));
        assert_eq!(percent(0, 0), None);
        assert_eq!(downtime(3, 1, 86_400), Some(21_600));
    }
}
