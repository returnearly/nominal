use laravel::model::{Relation as _, create, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;

use crate::models::{MaintenanceWindow, Monitor};

/// The fields to change on a maintenance window. `None` keeps the window's current value, or the
/// default for a new window.
#[derive(Debug, Clone, Default)]
pub struct MaintenanceWindowInput {
    pub title: Option<String>,
    /// `Some(None)` clears the message.
    pub message: Option<Option<String>>,
    pub starts_at: Option<Timestamp>,
    /// `Some(None)` makes the window open-ended.
    pub ends_at: Option<Option<Timestamp>>,
    pub applies_to_all: Option<bool>,
    pub monitor_ids: Option<Vec<Uuid>>,
}

/// Creates a maintenance window, or updates `window`, after checking that it has a title, ends
/// after it starts, and covers at least one monitor unless it applies to all of them.
pub async fn save_maintenance_window(
    input: MaintenanceWindowInput,
    window: Option<MaintenanceWindow>,
) -> laravel::Result<MaintenanceWindow> {
    let applies_to_all = input
        .applies_to_all
        .or(window.as_ref().map(|window| window.applies_to_all))
        .unwrap_or(false);
    let starts_at = input
        .starts_at
        .or(window.as_ref().map(|window| window.starts_at))
        .unwrap_or_else(|| laravel::now().timestamp());
    let ends_at = match input.ends_at {
        Some(ends_at) => ends_at,
        None => window.as_ref().and_then(|window| window.ends_at),
    };

    if ends_at.is_some_and(|ends_at| ends_at <= starts_at) {
        return Err(InvalidInput::new()
            .with("ends_at", "The end time must be after the start time.")
            .into());
    }

    let title = input
        .title
        .or(window.as_ref().map(|window| window.title.clone()))
        .filter(|title| !title.trim().is_empty());

    let Some(title) = title else {
        return Err(InvalidInput::new().with("title", "A title is required.").into());
    };

    let mut monitor_ids = input.monitor_ids;

    if !applies_to_all {
        if monitor_ids.is_none() {
            monitor_ids = Some(match &window {
                Some(window) => window.monitors().query().pluck(Monitor::id).await?,
                None => Vec::new(),
            });
        }

        if monitor_ids.as_ref().is_some_and(Vec::is_empty) {
            return Err(InvalidInput::new()
                .with(
                    "monitorIds",
                    "Select at least one monitor, or apply this window to all monitors.",
                )
                .into());
        }
    }

    let message = match input.message {
        Some(message) => message.filter(|message| !message.is_empty()),
        None => window.as_ref().and_then(|window| window.message.clone()),
    };

    let window = match window {
        Some(mut window) => {
            update!(window {
                title,
                message,
                starts_at,
                ends_at,
                applies_to_all,
            })
            .await?;

            window
        }
        None => {
            create!(MaintenanceWindow {
                title,
                message,
                starts_at,
                ends_at,
                applies_to_all,
            })
            .await?
        }
    };

    if applies_to_all {
        window.monitors().sync(Vec::<Uuid>::new()).await?;
    } else if let Some(monitor_ids) = monitor_ids {
        window.monitors().sync(monitor_ids).await?;
    }

    Ok(window)
}

/// Puts one monitor into maintenance with a window of its own, starting now unless told otherwise.
pub async fn start_monitor_maintenance(
    monitor: &Monitor,
    mut input: MaintenanceWindowInput,
) -> laravel::Result<MaintenanceWindow> {
    input.title = input.title.or_else(|| Some("Maintenance".into()));
    input.message = Some(input.message.flatten());
    input.starts_at = input.starts_at.or_else(|| Some(laravel::now().timestamp()));
    input.ends_at = Some(input.ends_at.flatten());
    input.applies_to_all = Some(false);
    input.monitor_ids = Some(vec![monitor.id]);

    save_maintenance_window(input, None).await
}

/// Takes a monitor out of its active maintenance windows: a window covering only this monitor
/// ends, and a window shared with others just drops it. Windows for all monitors stay.
pub async fn end_monitor_maintenance(monitor: &Monitor) -> laravel::Result<()> {
    let windows = MaintenanceWindow::query()
        .filter(
            MaintenanceWindow::active()
                & MaintenanceWindow::applies_to_all.eq(false)
                & MaintenanceWindow::monitors.exists_where(Monitor::id.eq(monitor.id)),
        )
        .with_count(MaintenanceWindow::monitors)
        .get()
        .await?;

    for window in windows {
        if window.monitors.count() <= 1 {
            end_maintenance_window(window).await?;

            continue;
        }

        window.monitors().detach(monitor.id).await?;
    }

    Ok(())
}

pub async fn cancel_maintenance_window(mut window: MaintenanceWindow) -> laravel::Result<MaintenanceWindow> {
    if window.cancelled_at.is_none() {
        update!(window {
            cancelled_at: laravel::now()
        })
        .await?;
    }

    Ok(window)
}

/// Ends an active window now, or cancels one that hasn't started. A cancelled window stays as is.
pub async fn end_maintenance_window(mut window: MaintenanceWindow) -> laravel::Result<MaintenanceWindow> {
    if window.cancelled_at.is_some() {
        return Ok(window);
    }

    let now = laravel::now().timestamp();

    if window.is_scheduled_at(now) {
        update!(window { cancelled_at: now }).await?;
    } else if window.is_active_at(now) {
        update!(window { ends_at: now }).await?;
    }

    Ok(window)
}
