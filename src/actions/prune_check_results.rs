use laravel::time::{Dates, ToSpan};

use crate::enums::AggregateGranularity;
use crate::models::{CheckAggregate, CheckResult, Monitor};

/// Hourly aggregates back the 90-day uptime window and badges, with a day to spare.
pub const HOURLY_AGGREGATE_RETENTION_DAYS: i64 = 91;
/// Daily aggregates back scheduled reports.
pub const DAILY_AGGREGATE_RETENTION_DAYS: i64 = 366;

/// Deletes each monitor's results older than its retention period, its aggregates older than
/// theirs, and the whole history of deleted monitors. Returns how many results were deleted.
pub async fn prune_check_results() -> laravel::Result<u64> {
    let monitors = Monitor::query().get().await?;
    let now = laravel::now();
    let cutoff = |days: i64| now.minus(days.days()).timestamp();
    let mut deleted = 0;

    for monitor in monitors {
        if monitor.is_trashed() {
            deleted += monitor.check_results().delete().await?;
            monitor.check_aggregates().delete().await?;
            continue;
        }

        let retention = i64::from(monitor.retention_days);

        deleted += monitor
            .check_results()
            .filter(CheckResult::checked_at.lt(cutoff(retention)))
            .delete()
            .await?;

        for (granularity, minimum) in [
            (AggregateGranularity::Hour, HOURLY_AGGREGATE_RETENTION_DAYS),
            (AggregateGranularity::Day, DAILY_AGGREGATE_RETENTION_DAYS),
        ] {
            monitor
                .check_aggregates()
                .filter(
                    CheckAggregate::granularity.eq(granularity)
                        & CheckAggregate::period_start.lt(cutoff(retention.max(minimum))),
                )
                .delete()
                .await?;
        }
    }

    Ok(deleted)
}
