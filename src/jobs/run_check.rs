use laravel::container::Inject;
use laravel::queue::{Queueable, job};
use laravel::str::Uuid;

use crate::actions::{CheckMonitor, record_check_result};
use crate::enums::MonitorStatus;
use crate::models::{Monitor, Probe};

/// Runs one check of a monitor, from one probe or, for heartbeats, from none.
///
/// The job carries IDs rather than models, and quietly does nothing when the monitor was deleted,
/// disabled, or paused, or its probe was removed or disabled, while it waited on the queue.
#[derive(Queueable)]
pub struct RunCheck {
    pub monitor_id: Uuid,
    pub probe_id: Option<Uuid>,
}

#[job(tries = 1)]
impl RunCheck {
    async fn handle(self, checker: Inject<CheckMonitor>) -> laravel::Result<()> {
        let Some(mut monitor) = Monitor::query()
            .filter(Monitor::id.eq(self.monitor_id) & Monitor::not_deleted())
            .with(Monitor::conditions)
            .first()
            .await?
        else {
            return Ok(());
        };

        if !monitor.enabled || monitor.status == MonitorStatus::Paused {
            return Ok(());
        }

        if let Some(probe_id) = self.probe_id {
            let probe = Probe::find(probe_id).await?;

            if !probe.is_some_and(|probe| probe.enabled) {
                return Ok(());
            }
        }

        let result = checker.handle(&mut monitor).await?;

        record_check_result(&mut monitor, self.probe_id, &result).await?;

        Ok(())
    }
}
