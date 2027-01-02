use laravel::model::update;

use crate::enums::MonitorStatus;
use crate::events::MonitorStatusUpdated;
use crate::models::Monitor;

/// Stops checking a monitor until it's resumed. Pausing a paused monitor does nothing.
pub async fn pause_monitor(monitor: &mut Monitor) -> laravel::Result<()> {
    if monitor.status == MonitorStatus::Paused {
        return Ok(());
    }

    let previous = monitor.status;

    update!(monitor {
        status: MonitorStatus::Paused,
        last_status_changed_at: laravel::now(),
    })
    .await?;

    broadcast_status(monitor, previous).await;

    Ok(())
}

/// Puts a paused monitor back to pending and makes it due right away, or after one window for
/// a heartbeat.
pub async fn resume_monitor(monitor: &mut Monitor) -> laravel::Result<()> {
    if monitor.status != MonitorStatus::Paused {
        return Ok(());
    }

    let previous = monitor.status;
    let now = laravel::now().timestamp();
    // A heartbeat gets a full window to ping before it counts as missed.
    let next_check_at = if monitor.monitor_type.is_heartbeat() {
        monitor.next_check_after(now)
    } else {
        now
    };

    update!(monitor {
        status: MonitorStatus::Pending,
        next_check_at,
        last_status_changed_at: now,
    })
    .await?;

    broadcast_status(monitor, previous).await;

    Ok(())
}

async fn broadcast_status(monitor: &Monitor, previous: MonitorStatus) {
    let dispatched = match MonitorStatusUpdated::new(monitor, previous).await {
        Ok(event) => event.dispatch().await,
        Err(error) => Err(error),
    };

    if let Err(error) = dispatched {
        laravel::report(error);
    }
}

/// Deletes a monitor's history and resets its counters and alerting state. A monitor that was up
/// or down goes back to pending; a paused one stays paused.
pub async fn clear_monitor_statistics(monitor: &mut Monitor) -> laravel::Result<()> {
    let id = monitor.id;

    let (fresh, previous) = laravel::db::transaction(async |_| {
        let mut monitor = Monitor::lock(id).await?;
        let previous = monitor.status;

        monitor.check_results().delete().await?;
        monitor.check_aggregates().delete().await?;

        let cleared = crate::jobs::AlertState {
            triggered: false,
            triggered_at: None,
            last_notified_at: None,
        };
        for channel in monitor.notification_channels().get().await? {
            cleared.write(&monitor, &channel).await?;
        }

        let (status, last_status_changed_at) = match previous {
            MonitorStatus::Up | MonitorStatus::Down => (MonitorStatus::Pending, Some(laravel::now().timestamp())),
            status => (status, monitor.last_status_changed_at),
        };

        update!(monitor {
            consecutive_successes: 0,
            consecutive_failures: 0,
            last_checked_at: None::<laravel::time::Timestamp>,
            status,
            last_status_changed_at,
        })
        .await?;

        Ok((monitor, previous))
    })
    .await?;

    *monitor = fresh;

    if monitor.status != previous {
        broadcast_status(monitor, previous).await;
    }

    Ok(())
}
