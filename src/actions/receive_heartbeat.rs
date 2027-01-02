use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;

use super::record_check_result;
use crate::checking::ProbeResult;
use crate::enums::{HeartbeatSignal, MonitorStatus};
use crate::models::{CheckResult, Monitor};

/// Records a ping from a heartbeat client.
///
/// A `start` ping marks the job as running and gives it one interval to finish. A `finish` or
/// `error` ping records a result, timed from the start ping when there was one, or else from the
/// latency the client reported. Pings to a paused monitor are ignored.
pub async fn receive_heartbeat(
    monitor: &mut Monitor,
    signal: HeartbeatSignal,
    latency_ms: Option<i64>,
) -> laravel::Result<Option<CheckResult>> {
    let id = monitor.id;
    let (fresh, result) = db::transaction(async |_| {
        let mut monitor = Monitor::lock(id).await?;
        let result = receive(&mut monitor, signal, latency_ms).await?;

        Ok((monitor, result))
    })
    .await?;
    *monitor = fresh;

    Ok(result)
}

async fn receive(
    monitor: &mut Monitor,
    signal: HeartbeatSignal,
    latency_ms: Option<i64>,
) -> laravel::Result<Option<CheckResult>> {
    if monitor.status == MonitorStatus::Paused {
        return Ok(None);
    }

    let now = laravel::now().timestamp();

    if signal == HeartbeatSignal::Start {
        let next_check_at = monitor.next_check_after(now);

        update!(monitor {
            heartbeat_started_at: now,
            next_check_at,
        })
        .await?;

        return Ok(None);
    }

    let duration_ms = match monitor.heartbeat_started_at {
        Some(started_at) => Some(now.duration_since(started_at).as_millis().max(0) as i64),
        None => latency_ms,
    };
    let success = signal.succeeded();

    update!(monitor {
        last_heartbeat_at: now,
        heartbeat_started_at: None::<Timestamp>,
    })
    .await?;

    let result = ProbeResult {
        success,
        connected: success,
        latency_ms: duration_ms,
        message: (!success).then(|| "Heartbeat reported an error".to_string()),
        ..ProbeResult::default()
    };

    record_check_result(monitor, None, &result).await
}
