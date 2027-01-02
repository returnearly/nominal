use laravel::container::Inject;
use laravel::queue::{Queueable, job};
use laravel::str::Uuid;

use crate::actions::{CheckMonitor, MAX_TIMEOUT_SECONDS, record_check_result};
use crate::checking::ProbeResult;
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

/// Heartbeat checks have their own queue so a backlog of network checks can't delay them.
pub const HEARTBEATS_QUEUE: &str = "heartbeats";

/// One check per monitor and probe is queued or running at a time. The timeout leaves room for
/// the longest monitor timeout plus a domain lookup.
#[job(tries = 1, timeout = 5.minutes(), unique_for = 10.minutes())]
impl RunCheck {
    fn unique_id(&self) -> String {
        match self.probe_id {
            Some(probe_id) => format!("{}:{probe_id}", self.monitor_id),
            None => self.monitor_id.to_string(),
        }
    }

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

        let deadline = std::time::Duration::from_secs(MAX_TIMEOUT_SECONDS as u64 * 2);
        let result = match tokio::time::timeout(deadline, checker.handle(&mut monitor)).await {
            Ok(result) => result?,
            Err(_) => ProbeResult {
                message: Some(format!("Check did not finish within {}s", deadline.as_secs())),
                ..ProbeResult::default()
            },
        };

        record_check_result(&mut monitor, self.probe_id, &result).await?;

        Ok(())
    }
}
