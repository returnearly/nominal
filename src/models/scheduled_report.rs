use laravel::db::Json;
use laravel::model::{BelongsToMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::enums::{ScheduledReportCadence, ScheduledReportScope, ScheduledReportType};
use crate::models::Monitor;

#[model]
pub struct ScheduledReport {
    pub id: Uuid,
    pub name: String,
    #[default]
    pub enabled: bool,
    #[column("type")]
    #[serde(rename = "type")]
    pub report_type: ScheduledReportType,
    pub cadence: ScheduledReportCadence,
    /// Wall-clock `HH:MM` in the application's timezone...
    pub send_time: String,
    /// ISO weekday, where 1 is Monday and 7 is Sunday...
    pub weekday: Option<i32>,
    pub day_of_month: Option<i32>,
    pub scope: ScheduledReportScope,
    pub tags: Option<Json<Vec<String>>>,
    pub recipients: Json<Vec<String>>,
    pub next_run_at: Option<Timestamp>,
    pub last_sent_at: Option<Timestamp>,
    pub last_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(table = "scheduled_report_monitor", filter = Monitor::deleted_at.is_null())]
    pub monitors: BelongsToMany<Monitor>,
}

impl ScheduledReport {
    pub fn tag_list(&self) -> &[String] {
        self.tags.as_deref().map_or(&[], Vec::as_slice)
    }

    pub fn schedule_label(&self) -> String {
        let time = &self.send_time;

        match self.cadence {
            ScheduledReportCadence::Daily => format!("Daily at {time}"),
            ScheduledReportCadence::Weekly => format!("Weekly on {} at {time}", self.weekday_name()),
            ScheduledReportCadence::Monthly => {
                format!("Monthly on day {} at {time}", self.day_of_month.unwrap_or(1))
            }
        }
    }

    pub fn weekday_name(&self) -> &'static str {
        match self.weekday {
            Some(2) => "Tuesday",
            Some(3) => "Wednesday",
            Some(4) => "Thursday",
            Some(5) => "Friday",
            Some(6) => "Saturday",
            Some(7) => "Sunday",
            _ => "Monday",
        }
    }
}
