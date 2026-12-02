//! Uptime report values, computed in UTC, which is the PHP app's fixed timezone.

use laravel::time::{Dates, Timestamp};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPeriod {
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

impl ReportPeriod {
    pub fn seconds(&self) -> i64 {
        (self.ends_at.as_second() - self.starts_at.as_second()).abs()
    }

    pub fn label(&self) -> String {
        period_label(self.starts_at, self.ends_at)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UptimeReportRow {
    pub name: String,
    pub uptime_percent: Option<f64>,
    pub downtime_seconds: Option<i64>,
    pub outages: i64,
}

impl UptimeReportRow {
    pub fn uptime_label(&self) -> String {
        uptime_label(self.uptime_percent)
    }

    pub fn downtime_label(&self) -> String {
        self.downtime_seconds.map_or_else(|| "no data".into(), duration)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UptimeReportSummary {
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub uptime_percent: Option<f64>,
    pub downtime_seconds: Option<i64>,
    pub outages: i64,
    pub note: Option<String>,
    pub rows: Vec<UptimeReportRow>,
}

impl UptimeReportSummary {
    pub fn period_label(&self) -> String {
        period_label(self.starts_at, self.ends_at)
    }

    pub fn uptime_label(&self) -> String {
        uptime_label(self.uptime_percent)
    }

    pub fn downtime_label(&self) -> String {
        self.downtime_seconds.map_or_else(|| "no data".into(), duration)
    }

    /// The summary as the scheduled report email's view reads it, with every label rendered.
    pub fn view_data(&self) -> UptimeReportView {
        UptimeReportView {
            period: self.period_label(),
            uptime: self.uptime_label(),
            downtime: self.downtime_label(),
            outages: self.outages,
            note: self.note.clone(),
            rows: self
                .rows
                .iter()
                .map(|row| UptimeReportRowView {
                    name: row.name.replace('|', "/"),
                    uptime: row.uptime_label(),
                    downtime: row.downtime_label(),
                    outages: row.outages,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct UptimeReportView {
    pub period: String,
    pub uptime: String,
    pub downtime: String,
    pub outages: i64,
    pub note: Option<String>,
    pub rows: Vec<UptimeReportRowView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UptimeReportRowView {
    pub name: String,
    pub uptime: String,
    pub downtime: String,
    pub outages: i64,
}

/// `Xh Ym`, `Xh`, or `Ym`, dropping seconds.
pub fn duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;

    match (hours, minutes) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// PHP's `M j, Y` date, such as `Dec 2, 2026`.
pub fn date_label(at: Timestamp) -> String {
    at.format("%b %-d, %Y")
}

fn period_label(starts_at: Timestamp, ends_at: Timestamp) -> String {
    format!("{}–{}", date_label(starts_at), date_label(ends_at))
}

fn uptime_label(percent: Option<f64>) -> String {
    percent.map_or_else(|| "no data".into(), |percent| format!("{percent:.3}%"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_match_php() {
        assert_eq!(duration(0), "0m");
        assert_eq!(duration(59), "0m");
        assert_eq!(duration(3600), "1h");
        assert_eq!(duration(3660), "1h 1m");
        assert_eq!(duration(-5), "0m");
    }

    #[test]
    fn uptime_labels_use_three_decimals() {
        assert_eq!(uptime_label(Some(99.95)), "99.950%");
        assert_eq!(uptime_label(None), "no data");
    }
}
