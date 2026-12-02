use std::collections::HashMap;

use laravel::db::{self, FromRow};
use laravel::str::Uuid;
use laravel::time::{SignedDuration, Timestamp};
use serde::Serialize;

use crate::enums::AggregateGranularity;
use crate::models::CheckAggregate;

const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;

/// A monitor's uptime percentages, rounded to four decimals; `None` where there are no checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct MonitorUptime {
    pub one_hour: Option<f64>,
    pub twenty_four_hours: Option<f64>,
    pub seven_days: Option<f64>,
    pub thirty_days: Option<f64>,
    pub ninety_days: Option<f64>,
}

#[derive(Debug, Default, FromRow)]
struct RecentCounts {
    monitor_id: Uuid,
    up_1h: i64,
    down_1h: i64,
    up_24h: i64,
    down_24h: i64,
    up_current_hour: i64,
    down_current_hour: i64,
}

#[derive(Debug, Default, FromRow)]
struct WindowCounts {
    monitor_id: Uuid,
    up_7d: i64,
    down_7d: i64,
    up_30d: i64,
    down_30d: i64,
    up_90d: i64,
    down_90d: i64,
}

/// Uptime over the last hour and day from raw results, and over 7, 30, and 90 days from the
/// hourly rollups plus the current hour. Monitors without rollups yet count raw results.
pub async fn compute_monitor_uptime(monitor_ids: &[Uuid]) -> laravel::Result<HashMap<Uuid, MonitorUptime>> {
    let mut ids = monitor_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();

    if ids.is_empty() {
        return Ok(HashMap::new());
    }

    let now = laravel::now().timestamp();
    let current_hour = start_of_hour(now);
    let hour_ago = now - SignedDuration::from_secs(HOUR);
    let day_ago = now - SignedDuration::from_secs(DAY);
    let week_ago = now - SignedDuration::from_secs(7 * DAY);
    let month_ago = now - SignedDuration::from_secs(30 * DAY);
    let ninety_days_ago = now - SignedDuration::from_secs(90 * DAY);

    let recent: HashMap<Uuid, RecentCounts> = db::query!(
        "SELECT monitor_id,
            COUNT(CASE WHEN checked_at >= {hour_ago} AND success THEN 1 END) AS up_1h,
            COUNT(CASE WHEN checked_at >= {hour_ago} AND NOT success THEN 1 END) AS down_1h,
            COUNT(CASE WHEN success THEN 1 END) AS up_24h,
            COUNT(CASE WHEN NOT success THEN 1 END) AS down_24h,
            COUNT(CASE WHEN checked_at >= {current_hour} AND success THEN 1 END) AS up_current_hour,
            COUNT(CASE WHEN checked_at >= {current_hour} AND NOT success THEN 1 END) AS down_current_hour
        FROM check_results
        WHERE monitor_id IN ({...ids}) AND checked_at >= {day_ago}
        GROUP BY monitor_id"
    )
    .select_as::<RecentCounts>()
    .await?
    .into_iter()
    .map(|row| (row.monitor_id, row))
    .collect();

    let mut hourly: HashMap<Uuid, Vec<CheckAggregate>> = HashMap::new();

    for row in CheckAggregate::query()
        .filter(
            CheckAggregate::monitor_id.is_in(ids.clone())
                & CheckAggregate::probe_id.is_null()
                & CheckAggregate::granularity.eq(AggregateGranularity::Hour)
                & CheckAggregate::period_start.ge(start_of_hour(ninety_days_ago))
                & CheckAggregate::period_start.lt(current_hour),
        )
        .get()
        .await?
    {
        hourly.entry(row.monitor_id).or_default().push(row);
    }

    let fallback_ids: Vec<Uuid> = ids.iter().filter(|id| !hourly.contains_key(id)).copied().collect();
    let fallback: HashMap<Uuid, WindowCounts> = if fallback_ids.is_empty() {
        HashMap::new()
    } else {
        db::query!(
            "SELECT monitor_id,
                COUNT(CASE WHEN checked_at >= {week_ago} AND success THEN 1 END) AS up_7d,
                COUNT(CASE WHEN checked_at >= {week_ago} AND NOT success THEN 1 END) AS down_7d,
                COUNT(CASE WHEN checked_at >= {month_ago} AND success THEN 1 END) AS up_30d,
                COUNT(CASE WHEN checked_at >= {month_ago} AND NOT success THEN 1 END) AS down_30d,
                COUNT(CASE WHEN success THEN 1 END) AS up_90d,
                COUNT(CASE WHEN NOT success THEN 1 END) AS down_90d
            FROM check_results
            WHERE monitor_id IN ({...fallback_ids}) AND checked_at >= {ninety_days_ago}
            GROUP BY monitor_id"
        )
        .select_as::<WindowCounts>()
        .await?
        .into_iter()
        .map(|row| (row.monitor_id, row))
        .collect()
    };

    let empty_recent = RecentCounts::default();
    let empty_window = WindowCounts::default();

    Ok(ids
        .into_iter()
        .map(|id| {
            let row = recent.get(&id).unwrap_or(&empty_recent);
            let (current_up, current_down) = (row.up_current_hour, row.down_current_hour);

            let (seven_days, thirty_days, ninety_days) = match hourly.get(&id) {
                Some(hours) => {
                    let from_hours = |from: Timestamp| {
                        let (up, down) = hours
                            .iter()
                            .filter(|hour| hour.period_start >= start_of_hour(from))
                            .fold((current_up, current_down), |(up, down), hour| {
                                (up + i64::from(hour.up_count), down + i64::from(hour.down_count))
                            });

                        percent(up, down)
                    };

                    (from_hours(week_ago), from_hours(month_ago), from_hours(ninety_days_ago))
                }
                None => {
                    let window = fallback.get(&id).unwrap_or(&empty_window);

                    (
                        percent(window.up_7d, window.down_7d),
                        percent(window.up_30d, window.down_30d),
                        percent(window.up_90d, window.down_90d),
                    )
                }
            };

            let uptime = MonitorUptime {
                one_hour: percent(row.up_1h, row.down_1h),
                twenty_four_hours: percent(row.up_24h, row.down_24h),
                seven_days,
                thirty_days,
                ninety_days,
            };

            (id, uptime)
        })
        .collect())
}

pub async fn compute_one_monitor_uptime(monitor_id: Uuid) -> laravel::Result<MonitorUptime> {
    Ok(compute_monitor_uptime(&[monitor_id])
        .await?
        .remove(&monitor_id)
        .unwrap_or_default())
}

fn start_of_hour(at: Timestamp) -> Timestamp {
    let second = at.as_second();

    Timestamp::from_second(second - second.rem_euclid(HOUR)).unwrap_or(at)
}

#[allow(clippy::cast_precision_loss)]
fn percent(up: i64, down: i64) -> Option<f64> {
    let total = up + down;

    if total == 0 {
        return None;
    }

    Some((100.0 * up as f64 / total as f64 * 10_000.0).round() / 10_000.0)
}
