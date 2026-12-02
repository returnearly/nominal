use laravel::db::Json;
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::validation::InvalidInput;

use crate::actions::{next_scheduled_report_run, normalize_tags};
use crate::enums::{ScheduledReportCadence, ScheduledReportScope, ScheduledReportType};
use crate::models::{Monitor, ScheduledReport};
use crate::notifications::is_email;

/// The fields to change on a scheduled report. `None` keeps the current value.
#[derive(Debug, Clone, Default)]
pub struct ScheduledReportInput {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    pub report_type: Option<ScheduledReportType>,
    pub cadence: Option<ScheduledReportCadence>,
    pub send_time: Option<String>,
    pub weekday: Option<i32>,
    pub day_of_month: Option<i32>,
    pub scope: Option<ScheduledReportScope>,
    /// `Some(None)` clears the tags.
    pub tags: Option<Option<Vec<String>>>,
    pub recipients: Option<Vec<String>>,
    pub monitor_ids: Option<Vec<Uuid>>,
}

/// Creates a scheduled report, or updates `report`, and schedules its next run.
pub async fn save_scheduled_report(
    input: ScheduledReportInput,
    report: Option<ScheduledReport>,
) -> laravel::Result<ScheduledReport> {
    let existing = report.as_ref();
    let report_type = input
        .report_type
        .or(existing.map(|report| report.report_type))
        .unwrap_or(ScheduledReportType::Uptime);
    let cadence = input
        .cadence
        .or(existing.map(|report| report.cadence))
        .unwrap_or(ScheduledReportCadence::Weekly);
    let scope = input
        .scope
        .or(existing.map(|report| report.scope))
        .unwrap_or(ScheduledReportScope::All);
    let name = input
        .name
        .or(existing.map(|report| report.name.clone()))
        .unwrap_or_default()
        .trim()
        .to_string();

    if name.is_empty() {
        return Err(invalid("name", "A name is required."));
    }

    let recipients = match input.recipients {
        None => existing.map(|report| report.recipients.to_vec()).unwrap_or_default(),
        Some(recipients) if contains_invalid_recipient(&recipients) => {
            return Err(invalid("recipients", "Enter valid email addresses."));
        }
        Some(recipients) => normalize_recipients(&recipients),
    };

    if recipients.is_empty() {
        return Err(invalid("recipients", "Add at least one email address."));
    }

    let tags = match input.tags {
        Some(tags) => normalize_tags(&tags.unwrap_or_default()),
        None => existing.map(|report| report.tag_list().to_vec()).unwrap_or_default(),
    };

    if scope == ScheduledReportScope::Tags && tags.is_empty() {
        return Err(invalid("tags", "Add at least one tag."));
    }

    let monitor_ids = if scope == ScheduledReportScope::Monitors {
        let ids = match (input.monitor_ids, existing) {
            (Some(ids), _) => ids,
            (None, Some(report)) => report.monitors().query().pluck(Monitor::id).await?,
            (None, None) => Vec::new(),
        };
        let ids = Monitor::query()
            .filter(Monitor::id.is_in(ids))
            .pluck(Monitor::id)
            .await?;

        if ids.is_empty() {
            return Err(InvalidInput::new()
                .with("monitor_ids", "Select at least one monitor.")
                .with("monitorIds", "Select at least one monitor.")
                .into());
        }

        ids
    } else {
        Vec::new()
    };

    let enabled = input.enabled.or(existing.map(|report| report.enabled)).unwrap_or(true);
    let send_time = parse_send_time(
        input
            .send_time
            .as_deref()
            .or(existing.map(|report| report.send_time.as_str()))
            .unwrap_or("08:00"),
    )?;
    let weekday = bounded(
        input
            .weekday
            .or(existing.and_then(|report| report.weekday))
            .unwrap_or(1),
        1,
        7,
        "weekday",
    )?;
    let day_of_month = bounded(
        input
            .day_of_month
            .or(existing.and_then(|report| report.day_of_month))
            .unwrap_or(1),
        1,
        28,
        "day_of_month",
    )?;

    let mut report = match report {
        Some(mut report) => {
            update!(report {
                name,
                enabled,
                report_type,
                cadence,
                send_time,
                weekday,
                day_of_month,
                scope,
                tags: Some(Json(tags)),
                recipients: Json(recipients),
            })
            .await?;

            report
        }
        None => {
            create!(ScheduledReport {
                name,
                enabled,
                report_type,
                cadence,
                send_time,
                weekday,
                day_of_month,
                scope,
                tags: Some(Json(tags)),
                recipients: Json(recipients),
            })
            .await?
        }
    };

    let next_run_at = next_scheduled_report_run(&report, None);
    update!(report { next_run_at }).await?;
    report.monitors().sync(monitor_ids).await?;

    Ok(report)
}

/// Lowercased, deduplicated valid addresses; blanks and invalid entries are dropped.
pub fn normalize_recipients(recipients: &[String]) -> Vec<String> {
    let mut normalized: Vec<String> = Vec::new();

    for recipient in recipients {
        let recipient = recipient.trim().to_lowercase();

        if recipient.is_empty() || normalized.contains(&recipient) || !is_email(&recipient) {
            continue;
        }

        normalized.push(recipient);
    }

    normalized
}

pub fn contains_invalid_recipient(recipients: &[String]) -> bool {
    recipients.iter().any(|recipient| {
        let recipient = recipient.trim();

        !recipient.is_empty() && !is_email(&recipient.to_lowercase())
    })
}

/// `H:MM` or `HH:MM`, ignoring trailing seconds, as `HH:MM`.
fn parse_send_time(value: &str) -> laravel::Result<String> {
    let value = value.trim();
    let parsed = value.split_once(':').and_then(|(hour, rest)| {
        let minute = rest.get(..2)?;

        if hour.is_empty() || hour.len() > 2 || !hour.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        if !minute.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        Some((hour.parse::<u32>().ok()?, minute.parse::<u32>().ok()?))
    });

    match parsed {
        Some((hour, minute)) if hour <= 23 && minute <= 59 => Ok(format!("{hour:02}:{minute:02}")),
        _ => Err(invalid("send_time", "Enter a send time.")),
    }
}

fn bounded(value: i32, min: i32, max: i32, field: &str) -> laravel::Result<i32> {
    if value < min || value > max {
        return Err(invalid(field, &format!("Enter a number from {min} to {max}.")));
    }

    Ok(value)
}

fn invalid(field: &str, message: &str) -> laravel::Error {
    InvalidInput::new().with(field.to_string(), message.to_string()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_send_times() {
        assert_eq!(parse_send_time("8:05").unwrap(), "08:05");
        assert_eq!(parse_send_time("23:59:30").unwrap(), "23:59");
        assert!(parse_send_time("24:00").is_err());
        assert!(parse_send_time("noon").is_err());
    }

    #[test]
    fn normalizes_recipients() {
        let recipients = vec![" Ops@Example.com ".into(), "ops@example.com".into(), String::new()];

        assert_eq!(normalize_recipients(&recipients), vec!["ops@example.com"]);
        assert!(contains_invalid_recipient(&["nope".into()]));
        assert!(!contains_invalid_recipient(&[" ".into()]));
    }
}
