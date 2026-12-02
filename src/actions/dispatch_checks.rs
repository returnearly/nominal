use laravel::model::update;

use crate::enums::{MonitorStatus, MonitorType};
use crate::jobs::RunCheck;
use crate::models::{Monitor, Probe};

/// Queues a check for every monitor whose next check is due, one per enabled probe, and pushes
/// each queued monitor's next check out by its interval. Returns how many jobs were queued.
pub async fn dispatch_due_checks() -> laravel::Result<usize> {
    let now = laravel::now().timestamp();
    let monitors = Monitor::query()
        .filter(
            Monitor::not_deleted()
                & Monitor::enabled.eq(true)
                & Monitor::status.ne(MonitorStatus::Paused)
                & Monitor::next_check_at.le(now),
        )
        .with(Monitor::probes)
        .get()
        .await?;

    let mut dispatched = 0;

    for mut monitor in monitors {
        let queued = if monitor.monitor_type == MonitorType::Heartbeat {
            if monitor.heartbeat_is_running() {
                0
            } else {
                RunCheck::for_heartbeat(&monitor).dispatch().await?;
                1
            }
        } else {
            let probes: Vec<Probe> = monitor.probes.iter().filter(|probe| probe.enabled).cloned().collect();

            dispatch_to_probes(&monitor, &probes).await?
        };

        if queued == 0 {
            continue;
        }

        dispatched += queued;
        schedule_next_check(&mut monitor).await?;
    }

    Ok(dispatched)
}

/// Queues a check for one monitor right away, as saving or resuming it does.
///
/// With `saved`, a disabled monitor, or a type no probe checks, queues nothing.
pub async fn dispatch_monitor_check(monitor: &mut Monitor, saved: bool) -> laravel::Result<usize> {
    if monitor.status == MonitorStatus::Paused {
        return Ok(0);
    }

    if saved && (!monitor.enabled || !monitor.monitor_type.uses_outbound_probe()) {
        return Ok(0);
    }

    if monitor.monitor_type == MonitorType::Heartbeat {
        RunCheck::for_heartbeat(monitor).dispatch().await?;
        schedule_next_check(monitor).await?;

        return Ok(1);
    }

    let probes = monitor.probes().query().filter(Probe::enabled.eq(true)).get().await?;
    let dispatched = dispatch_to_probes(monitor, &probes).await?;

    if dispatched > 0 {
        schedule_next_check(monitor).await?;
    }

    Ok(dispatched)
}

async fn dispatch_to_probes(monitor: &Monitor, probes: &[Probe]) -> laravel::Result<usize> {
    for probe in probes {
        RunCheck {
            monitor_id: monitor.id,
            probe_id: Some(probe.id),
        }
        .dispatch()
        .on_queue(probe.queue.clone())
        .await?;
    }

    Ok(probes.len())
}

async fn schedule_next_check(monitor: &mut Monitor) -> laravel::Result<()> {
    let next_check_at = monitor.next_check_after(laravel::now().timestamp());

    update!(monitor { next_check_at }).await?;

    Ok(())
}

impl RunCheck {
    fn for_heartbeat(monitor: &Monitor) -> Self {
        Self {
            monitor_id: monitor.id,
            probe_id: None,
        }
    }
}
