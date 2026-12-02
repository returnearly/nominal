use laravel::time::Timestamp;

use crate::checking::{ProbeResult, now};
use crate::models::Monitor;

/// Judges a heartbeat monitor purely from the pings it has received; no network traffic.
#[derive(Clone, Copy, Debug, Default)]
pub struct CheckHeartbeat;

impl CheckHeartbeat {
    pub fn handle(&self, monitor: &Monitor) -> ProbeResult {
        self.handle_at(monitor, now())
    }

    pub fn handle_at(&self, monitor: &Monitor, now: Timestamp) -> ProbeResult {
        let window_start = now.as_microsecond() - i64::from(monitor.interval_seconds) * 1_000_000;
        let started = monitor.heartbeat_started_at;
        let running = started.is_some_and(|started| started.as_microsecond() > window_start);
        let hung = started.is_some_and(|started| started.as_microsecond() <= window_start);
        let fresh = monitor
            .last_heartbeat_at
            .is_some_and(|last| last.as_microsecond() >= window_start);
        let elapsed_ms = started.map(|started| (now.as_millisecond() - started.as_millisecond()).max(0));

        if hung {
            return result(false, elapsed_ms, Some("Heartbeat started but not finished"));
        }

        if running || fresh {
            return result(true, if running { elapsed_ms } else { Some(0) }, None);
        }

        result(false, None, Some("Heartbeat not received"))
    }
}

fn result(success: bool, latency_ms: Option<i64>, message: Option<&str>) -> ProbeResult {
    ProbeResult {
        success,
        connected: success,
        latency_ms,
        message: message.map(String::from),
        ..ProbeResult::default()
    }
}
