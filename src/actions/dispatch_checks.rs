use std::collections::BTreeMap;

use laravel::model::update;
use laravel::str::Uuid;
use laravel::time::SignedDuration;

use crate::enums::{MonitorStatus, MonitorType};
use crate::jobs::{HEARTBEATS_QUEUE, RunCheck};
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

    let mut batches: BTreeMap<String, Vec<RunCheck>> = BTreeMap::new();
    let mut schedules: BTreeMap<i32, Vec<Uuid>> = BTreeMap::new();

    for monitor in monitors {
        let jobs: Vec<(String, RunCheck)> = if monitor.monitor_type == MonitorType::Heartbeat {
            if monitor.heartbeat_is_running() {
                Vec::new()
            } else {
                vec![(HEARTBEATS_QUEUE.to_string(), RunCheck::for_heartbeat(&monitor))]
            }
        } else {
            monitor
                .probes
                .iter()
                .filter(|probe| probe.enabled)
                .map(|probe| (probe.queue.clone(), RunCheck::for_probe(&monitor, probe)))
                .collect()
        };

        if jobs.is_empty() {
            continue;
        }

        schedules.entry(monitor.interval_seconds).or_default().push(monitor.id);
        for (queue, job) in jobs {
            batches.entry(queue).or_default().push(job);
        }
    }

    // Schedule first, so a check that finishes quickly keeps the time it records.
    let scheduled_at = laravel::now().timestamp();
    for (interval, ids) in schedules {
        let next_check_at = scheduled_at + SignedDuration::from_secs(i64::from(interval));

        for ids in ids.chunks(500) {
            update!(Monitor::query().filter(Monitor::id.is_in(ids.to_vec())) { next_check_at }).await?;
        }
    }

    let mut dispatched = 0;
    for (queue, jobs) in batches {
        dispatched += push(queue, jobs).await?;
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

    let jobs: Vec<(String, RunCheck)> = if monitor.monitor_type == MonitorType::Heartbeat {
        vec![(HEARTBEATS_QUEUE.to_string(), RunCheck::for_heartbeat(monitor))]
    } else {
        monitor
            .probes()
            .query()
            .filter(Probe::enabled.eq(true))
            .get()
            .await?
            .iter()
            .map(|probe| (probe.queue.clone(), RunCheck::for_probe(monitor, probe)))
            .collect()
    };

    if jobs.is_empty() {
        return Ok(0);
    }

    schedule_next_check(monitor).await?;

    let mut dispatched = 0;
    for (queue, job) in jobs {
        dispatched += push(queue, vec![job]).await?;
    }

    Ok(dispatched)
}

/// Pushes jobs in bulk and counts those that weren't already queued.
async fn push(queue: String, jobs: Vec<RunCheck>) -> laravel::Result<usize> {
    let pushed = laravel::queue::bulk(jobs).on_queue(queue).await?;

    Ok(pushed.iter().flatten().count())
}

async fn schedule_next_check(monitor: &mut Monitor) -> laravel::Result<()> {
    let next_check_at = monitor.next_check_after(laravel::now().timestamp());

    update!(monitor { next_check_at }).await?;

    Ok(())
}

impl RunCheck {
    fn for_probe(monitor: &Monitor, probe: &Probe) -> Self {
        Self {
            monitor_id: monitor.id,
            probe_id: Some(probe.id),
        }
    }

    fn for_heartbeat(monitor: &Monitor) -> Self {
        Self {
            monitor_id: monitor.id,
            probe_id: None,
        }
    }
}
