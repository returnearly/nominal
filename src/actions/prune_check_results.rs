use laravel::time::{Dates, ToSpan};

use crate::models::{CheckAggregate, CheckResult, Monitor};

/// Deletes each monitor's results and aggregates older than its retention period, and returns how
/// many results were deleted. Soft-deleted monitors are skipped, as PHP's soft-delete scope skips them.
pub async fn prune_check_results() -> laravel::Result<u64> {
    let monitors = Monitor::query().filter(Monitor::not_deleted()).get().await?;
    let mut deleted = 0;

    for monitor in monitors {
        let cutoff = laravel::now()
            .minus(i64::from(monitor.retention_days).days())
            .timestamp();

        deleted += monitor
            .check_results()
            .filter(CheckResult::checked_at.lt(cutoff))
            .delete()
            .await?;

        monitor
            .check_aggregates()
            .filter(CheckAggregate::period_start.lt(cutoff))
            .delete()
            .await?;
    }

    Ok(deleted)
}
