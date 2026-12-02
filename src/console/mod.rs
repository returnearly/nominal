mod inspire;
mod nominal;

use laravel::schedule::{self, Schedule};
use laravel::time::ToSpan;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .command("nominal:dispatch-due-checks")
        .every_five_seconds()
        .without_overlapping_for(1.minutes());
    schedule.command("nominal:rollup-aggregates").hourly();
    schedule.command("nominal:prune-results").hourly();
    schedule
        .command("nominal:send-due-scheduled-reports")
        .every_minute()
        .without_overlapping();
}
