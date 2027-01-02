mod inspire;
mod nominal;

use laravel::schedule::{self, Schedule};
use laravel::time::ToSpan;

use crate::actions;

/// Tasks run inside the scheduler process, on one scheduler at a time.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(dispatch_due_checks)
        .name("nominal:dispatch-due-checks")
        .every_five_seconds()
        .without_overlapping_for(1.minutes())
        .on_one_runner();
    schedule
        .call(rollup_aggregates)
        .name("nominal:rollup-aggregates")
        .hourly()
        .without_overlapping_for(30.minutes())
        .on_one_runner();
    schedule
        .call(prune_results)
        .name("nominal:prune-results")
        .hourly()
        .without_overlapping_for(30.minutes())
        .on_one_runner();
    schedule
        .call(send_due_reports)
        .name("nominal:send-due-scheduled-reports")
        .every_minute()
        .without_overlapping_for(30.minutes())
        .on_one_runner();
}

async fn dispatch_due_checks() -> laravel::Result<()> {
    actions::dispatch_due_checks().await?;

    Ok(())
}

async fn rollup_aggregates() -> laravel::Result<()> {
    actions::rollup_check_aggregates(None).await?;

    Ok(())
}

async fn prune_results() -> laravel::Result<()> {
    actions::prune_check_results().await?;

    Ok(())
}

async fn send_due_reports() -> laravel::Result<()> {
    actions::send_due_scheduled_reports().await?;

    Ok(())
}
