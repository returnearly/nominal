use laravel::model::join_row;
use laravel::time::Timestamp;

/// Per-monitor alerting state for a notification channel...
#[join_row(table = "monitor_notification_channel")]
pub struct MonitorNotificationChannel {
    #[default]
    pub failure_threshold: i32,
    #[default]
    pub success_threshold: i32,
    #[default]
    pub send_on_resolved: bool,
    pub reminder_interval_seconds: Option<i32>,
    #[default]
    pub triggered: bool,
    pub triggered_at: Option<Timestamp>,
    pub last_notified_at: Option<Timestamp>,
}
