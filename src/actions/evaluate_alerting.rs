use laravel::db;
use laravel::model::Joined;
use laravel::time::{SignedDuration, Timestamp};

use crate::checking::ProbeResult;
use crate::enums::AlertKind;
use crate::jobs::{AlertState, DeliverAlert};
use crate::models::{Monitor, MonitorNotificationChannel, NotificationChannel};

/// Queues an alert for each of the monitor's channels whose thresholds the latest result crossed,
/// and keeps each channel's triggered state and reminder clock on the monitor's pivot row.
///
/// Call this inside the transaction that holds the monitor's row lock. The state is claimed there,
/// so overlapping checks can't alert twice. When delivery finally fails, [`DeliverAlert`] restores
/// the earlier state and the next check tries again.
pub async fn evaluate_alerting(monitor: &Monitor, result: &ProbeResult) -> laravel::Result<()> {
    if monitor.is_under_maintenance().await? {
        return Ok(());
    }

    let channels = monitor.notification_channels().joined().get().await?;
    let now = laravel::now().timestamp();

    for channel in channels {
        let Some(kind) = alert_kind(monitor, result, &channel, now) else {
            continue;
        };

        let previous = AlertState::from(&channel.join);

        if kind == AlertKind::Recovered && !channel.join.send_on_resolved {
            let cleared = AlertState {
                triggered: false,
                triggered_at: None,
                ..previous
            };
            cleared.write(monitor, &channel.model).await?;

            continue;
        }

        let claimed = match kind {
            AlertKind::Recovered => AlertState {
                triggered: false,
                triggered_at: None,
                last_notified_at: Some(now),
            },
            AlertKind::Down | AlertKind::Reminder => AlertState {
                triggered: true,
                triggered_at: if previous.triggered {
                    previous.triggered_at
                } else {
                    Some(now)
                },
                last_notified_at: Some(now),
            },
        };
        claimed.write(monitor, &channel.model).await?;

        let downtime_seconds = match kind {
            AlertKind::Recovered => previous
                .triggered_at
                .map(|at| (now.as_second() - at.as_second()).max(0)),
            AlertKind::Down | AlertKind::Reminder => None,
        };

        let job = DeliverAlert::new(
            monitor,
            channel.model.id,
            result,
            kind,
            downtime_seconds,
            previous,
            claimed,
        );

        db::after_commit(async move || {
            if let Err(error) = job.clone().dispatch().await {
                laravel::report(error);
                job.release_claim().await?;
            }

            Ok(())
        })
        .await?;
    }

    Ok(())
}

pub fn alert_kind(
    monitor: &Monitor,
    result: &ProbeResult,
    channel: &Joined<NotificationChannel, MonitorNotificationChannel>,
    now: Timestamp,
) -> Option<AlertKind> {
    let pivot = &channel.join;

    if !result.success {
        if monitor.consecutive_failures < pivot.failure_threshold {
            return None;
        }

        if !pivot.triggered {
            return Some(AlertKind::Down);
        }

        return reminder_due(pivot, now).then_some(AlertKind::Reminder);
    }

    if !pivot.triggered || monitor.consecutive_successes < pivot.success_threshold {
        return None;
    }

    open_long_enough(&channel.model, pivot, now).then_some(AlertKind::Recovered)
}

/// A channel with a minimum open time stays quiet about a recovery until the outage has lasted
/// that long, so a brief blip doesn't page someone twice.
fn open_long_enough(channel: &NotificationChannel, pivot: &MonitorNotificationChannel, now: Timestamp) -> bool {
    let minimum = channel.minimum_open_seconds;

    if minimum < 1 {
        return true;
    }

    pivot
        .triggered_at
        .is_none_or(|triggered_at| triggered_at + SignedDuration::from_secs(i64::from(minimum)) <= now)
}

fn reminder_due(pivot: &MonitorNotificationChannel, now: Timestamp) -> bool {
    let Some(interval) = pivot.reminder_interval_seconds.filter(|interval| *interval >= 1) else {
        return false;
    };

    pivot
        .last_notified_at
        .is_none_or(|last| last + SignedDuration::from_secs(i64::from(interval)) <= now)
}
