use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::str::Uuid;

use super::evaluate_alerting;
use crate::checking::ProbeResult;
use crate::enums::MonitorStatus;
use crate::events::{CheckCompleted, MonitorStatusUpdated};
use crate::metrics;
use crate::models::{CheckResult, Monitor, Probe};

/// Stores a check's result, moves the monitor's status and counters, tells the dashboard, and
/// decides whether any notification channel should hear about it.
///
/// The monitor is re-read under a row lock, so checks that finish together for one monitor apply
/// one after another. Returns `None` when the monitor was paused or deleted in the meantime.
pub async fn record_check_result(
    monitor: &mut Monitor,
    probe_id: Option<Uuid>,
    result: &ProbeResult,
) -> laravel::Result<Option<CheckResult>> {
    let id = monitor.id;
    let recorded = db::transaction_with_attempts(3, async |_| {
        let mut monitor = Monitor::lock(id).await?;

        // The check may have been in flight when the monitor was paused or deleted.
        if monitor.is_trashed() || monitor.status == MonitorStatus::Paused {
            return Ok((monitor, None));
        }

        let now = laravel::now().timestamp();
        let previous_status = monitor.status;

        let check_result = create!(CheckResult {
            monitor_id: id,
            probe_id,
            checked_at: now,
            success: result.success,
            latency_ms: result.latency_ms.map(saturating_i32),
            http_status: result.http_status.map(saturating_i32),
            resolved_ip: result.resolved_ip.clone(),
            certificate_expires_at: result.certificate_expires_at,
            domain_expires_at: result.domain_expires_at,
            message: result.message.clone(),
            condition_results: Json(result.condition_result_list()),
        })
        .await?;

        let (successes, failures, status) = if result.success {
            (monitor.consecutive_successes.saturating_add(1), 0, MonitorStatus::Up)
        } else {
            (0, monitor.consecutive_failures.saturating_add(1), MonitorStatus::Down)
        };
        let status_changed = status != previous_status;
        let next_check_at = monitor.next_check_after(now);
        let last_status_changed_at = if status_changed {
            Some(now)
        } else {
            monitor.last_status_changed_at
        };

        update!(monitor {
            consecutive_successes: successes,
            consecutive_failures: failures,
            status,
            last_checked_at: now,
            next_check_at,
            last_status_changed_at,
        })
        .await?;

        evaluate_alerting(&monitor, result).await?;

        Ok((monitor, Some((check_result, status_changed.then_some(previous_status)))))
    })
    .await?;

    let (fresh, outcome) = recorded;
    *monitor = fresh;

    let Some((check_result, previous_status)) = outcome else {
        return Ok(None);
    };

    let (snapshot, stored, outcome) = (monitor.clone(), check_result.clone(), result.clone());
    db::after_commit(async move || {
        broadcast(&snapshot, &stored, previous_status).await;
        record_metrics(&snapshot, probe_id, &outcome).await;

        Ok(())
    })
    .await?;

    Ok(Some(check_result))
}

/// Metrics are best-effort: a cache outage mustn't lose the result or skip alerting.
async fn record_metrics(monitor: &Monitor, probe_id: Option<Uuid>, result: &ProbeResult) {
    let probe = match probe_id {
        Some(id) => Probe::find(id).await.ok().flatten(),
        None => None,
    };

    if let Err(error) = metrics::record(monitor, probe.as_ref(), result).await {
        laravel::report(error);
    }
}

/// A broadcast that fails, say because Reverb is down, mustn't lose the result or skip alerting.
async fn broadcast(monitor: &Monitor, check_result: &CheckResult, previous_status: Option<MonitorStatus>) {
    if let Err(error) = CheckCompleted::new(check_result).dispatch().await {
        laravel::report(error);
    }

    let Some(previous_status) = previous_status else {
        return;
    };

    let dispatched = match MonitorStatusUpdated::new(monitor, previous_status).await {
        Ok(event) => event.dispatch().await,
        Err(error) => Err(error),
    };

    if let Err(error) = dispatched {
        laravel::report(error);
    }
}

fn saturating_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}
