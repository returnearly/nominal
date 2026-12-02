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

/// Puts a paused monitor back to pending and makes it due right away.
pub async fn resume_monitor(monitor: &mut Monitor) -> laravel::Result<()> {
    if monitor.status != MonitorStatus::Paused {
        return Ok(());
    }

    let previous = monitor.status;
    let now = laravel::now().timestamp();

    update!(monitor {
        status: MonitorStatus::Pending,
        next_check_at: now,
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
