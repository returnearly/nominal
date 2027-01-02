use laravel::db;
use laravel::notification;
use laravel::queue::{Attempt, Queueable, job};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::checking::ProbeResult;
use crate::enums::{AlertKind, MonitorStatus};
use crate::models::{Monitor, MonitorNotificationChannel, NotificationChannel};
use crate::notifications::MonitorAlert;

pub const ALERTS_QUEUE: &str = "alerts";
const TRIES: u32 = 4;

/// The alerting state kept on a monitor's link to one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertState {
    pub triggered: bool,
    pub triggered_at: Option<Timestamp>,
    pub last_notified_at: Option<Timestamp>,
}

impl From<&MonitorNotificationChannel> for AlertState {
    fn from(pivot: &MonitorNotificationChannel) -> Self {
        Self {
            triggered: pivot.triggered,
            triggered_at: pivot.triggered_at,
            last_notified_at: pivot.last_notified_at,
        }
    }
}

impl AlertState {
    pub async fn write(self, monitor: &Monitor, channel: &NotificationChannel) -> laravel::Result<()> {
        let values = MonitorNotificationChannel::values()
            .triggered(self.triggered)
            .triggered_at(self.triggered_at)
            .last_notified_at(self.last_notified_at);

        monitor.notification_channels().update_join_row(channel, values).await?;

        Ok(())
    }

    /// Compares at whole seconds, the precision the database keeps.
    fn matches(self, other: Self) -> bool {
        let seconds = |at: Option<Timestamp>| at.map(|at| at.as_second());

        self.triggered == other.triggered
            && seconds(self.triggered_at) == seconds(other.triggered_at)
            && seconds(self.last_notified_at) == seconds(other.last_notified_at)
    }
}

/// Delivers one alert to one channel, retrying with backoff.
#[derive(Clone, Queueable)]
pub struct DeliverAlert {
    pub monitor_id: Uuid,
    pub channel_id: Uuid,
    pub kind: AlertKind,
    pub status: MonitorStatus,
    pub downtime_seconds: Option<i64>,
    pub success: bool,
    pub latency_ms: Option<i64>,
    pub http_status: Option<i64>,
    pub resolved_ip: Option<String>,
    pub message: Option<String>,
    pub previous: AlertState,
    pub claimed: AlertState,
}

impl DeliverAlert {
    pub fn new(
        monitor: &Monitor,
        channel_id: Uuid,
        result: &ProbeResult,
        kind: AlertKind,
        downtime_seconds: Option<i64>,
        previous: AlertState,
        claimed: AlertState,
    ) -> Self {
        Self {
            monitor_id: monitor.id,
            channel_id,
            kind,
            status: monitor.status,
            downtime_seconds,
            success: result.success,
            latency_ms: result.latency_ms,
            http_status: result.http_status,
            resolved_ip: result.resolved_ip.clone(),
            message: result.message.clone(),
            previous,
            claimed,
        }
    }

    async fn deliver(&self) -> laravel::Result<()> {
        let Some(mut monitor) = Monitor::find(self.monitor_id).await? else {
            return Ok(());
        };
        let Some(channel) = NotificationChannel::find(self.channel_id).await? else {
            return Ok(());
        };

        if monitor.is_trashed() {
            return Ok(());
        }

        monitor.status = self.status;

        notification::to(&channel)
            .send(MonitorAlert {
                monitor,
                result: ProbeResult {
                    success: self.success,
                    connected: self.success,
                    latency_ms: self.latency_ms,
                    http_status: self.http_status,
                    resolved_ip: self.resolved_ip.clone(),
                    message: self.message.clone(),
                    ..ProbeResult::default()
                },
                kind: self.kind,
                downtime_seconds: self.downtime_seconds,
            })
            .await?;

        Ok(())
    }

    /// Restores the state from before this alert, unless a later check has moved it on.
    pub async fn release_claim(&self) -> laravel::Result<()> {
        db::transaction(async |_| {
            let Some(monitor) = Monitor::query()
                .filter(Monitor::id.eq(self.monitor_id))
                .lock_for_update()
                .first()
                .await?
            else {
                return Ok(());
            };

            let channel = monitor
                .notification_channels()
                .joined()
                .get()
                .await?
                .into_iter()
                .find(|channel| channel.model.id == self.channel_id);

            if let Some(channel) = channel
                && AlertState::from(&channel.join).matches(self.claimed)
            {
                self.previous.write(&monitor, &channel.model).await?;
            }

            Ok(())
        })
        .await
    }
}

#[job(
    name = "nominal.deliver-alert",
    queue = "alerts",
    tries = 4,
    backoff = [5.seconds(), 15.seconds(), 45.seconds()],
    timeout = 90.seconds(),
)]
impl DeliverAlert {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Err(error) = self.deliver().await else {
            return Ok(());
        };

        if attempt.connection() != "sync" && attempt.number() < TRIES {
            return Err(error);
        }

        // The next check tries again, so a dead channel doesn't fill the failed jobs table.
        laravel::report(error);

        self.release_claim().await
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        self.release_claim().await
    }
}
