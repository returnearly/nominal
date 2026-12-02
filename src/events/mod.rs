use laravel::event::Event;
use laravel::str::Uuid;

use crate::enums::MonitorStatus;
use crate::models::{CheckResult, Monitor};

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

#[derive(Event)]
#[event(broadcast(private = "monitors", private = "monitors.{monitor_id}", immediately))]
pub struct CheckCompleted {
    pub id: Uuid,
    pub monitor_id: Uuid,
    pub probe_id: Option<Uuid>,
    pub success: bool,
    pub latency_ms: Option<i32>,
    pub http_status: Option<i32>,
    pub checked_at: String,
    pub message: Option<String>,
}

impl CheckCompleted {
    pub fn new(result: &CheckResult) -> Self {
        Self {
            id: result.id,
            monitor_id: result.monitor_id,
            probe_id: result.probe_id,
            success: result.success,
            latency_ms: result.latency_ms,
            http_status: result.http_status,
            checked_at: result.checked_at.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
            message: result.message.clone(),
        }
    }
}

/// `status` is the monitor's effective status, so it reads `maintenance` during a window.
#[derive(Event)]
#[event(broadcast(private = "monitors", private = "monitors.{id}", immediately))]
pub struct MonitorStatusUpdated {
    pub id: Uuid,
    pub name: String,
    pub status: MonitorStatus,
    pub previous_status: MonitorStatus,
    pub consecutive_successes: i32,
    pub consecutive_failures: i32,
}

impl MonitorStatusUpdated {
    pub async fn new(monitor: &Monitor, previous_status: MonitorStatus) -> laravel::Result<Self> {
        Ok(Self {
            id: monitor.id,
            name: monitor.name.clone(),
            status: monitor.effective_status().await?,
            previous_status,
            consecutive_successes: monitor.consecutive_successes,
            consecutive_failures: monitor.consecutive_failures,
        })
    }
}
