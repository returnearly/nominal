use laravel::db::Condition;
use laravel::mail;
use laravel::model::update;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::time::{SignedDuration, Timestamp, ToSpan};

use super::compute_uptime_report;
use crate::enums::{ScheduledReportCadence, ScheduledReportScope, ScheduledReportType};
use crate::mail::ScheduledReportMail;
use crate::models::{Monitor, ScheduledReport};
use crate::reports::ReportPeriod;

const DAY: i64 = 86_400;

/// Sends every enabled report whose next run has come, oldest first, and returns how many ran.
pub async fn send_due_scheduled_reports() -> laravel::Result<usize> {
    let due = ScheduledReport::query()
        .filter(
            ScheduledReport::enabled.eq(true)
                & ScheduledReport::next_run_at.is_not_null()
                & ScheduledReport::next_run_at.le(laravel::now().timestamp()),
        )
        .order_by(ScheduledReport::next_run_at.asc())
        .get()
        .await?;
    let count = due.len();

    for mut report in due {
        send_scheduled_report(&mut report, true).await?;
    }

    Ok(count)
}

/// Emails a report to its recipients and records the outcome on the report. A failed delivery
/// is saved to `last_error` rather than returned, so one broken report doesn't stop the others.
pub async fn send_scheduled_report(report: &mut ScheduledReport, advance_schedule: bool) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    let (last_sent_at, last_error) = match deliver(report).await {
        Ok(()) => (Some(now), None),
        Err(error) => (report.last_sent_at, Some(error.to_string())),
    };

    let next_run_at = if advance_schedule {
        Some(next_scheduled_report_run(report, None))
    } else {
        report.next_run_at
    };

    update!(report {
        last_sent_at,
        last_error,
        next_run_at,
    })
    .await?;

    Ok(())
}

async fn deliver(report: &ScheduledReport) -> laravel::Result<()> {
    match report.report_type {
        ScheduledReportType::Uptime => {}
    }

    if report.recipients.is_empty() {
        return Err(laravel::Error::msg("Add at least one recipient."));
    }

    let summary = compute_uptime_report(report, None).await?;

    mail::to(report.recipients.0.clone())
        .send(ScheduledReportMail {
            report_name: report.name.clone(),
            summary,
        })
        .await?;

    Ok(())
}

/// The first send time after `after` (default now) for the report's cadence, in UTC.
pub fn next_scheduled_report_run(report: &ScheduledReport, after: Option<Timestamp>) -> Timestamp {
    let after = after.unwrap_or_else(|| laravel::now().timestamp());
    let today = utc_date(after);
    let time = send_time_seconds(&report.send_time);

    match report.cadence {
        ScheduledReportCadence::Daily => {
            let candidate = midnight(today) + seconds(time);

            if candidate <= after {
                candidate + seconds(DAY)
            } else {
                candidate
            }
        }
        ScheduledReportCadence::Weekly => {
            let weekday = report.weekday.unwrap_or(1).clamp(1, 7);
            let candidate = midnight(today) + seconds(time);
            let iso = i32::from(utc_date(candidate).weekday().to_monday_one_offset());
            let candidate = candidate + seconds(i64::from((weekday - iso + 7) % 7) * DAY);

            if candidate <= after {
                candidate + seconds(7 * DAY)
            } else {
                candidate
            }
        }
        ScheduledReportCadence::Monthly => {
            let day = i64::from(report.day_of_month.unwrap_or(1).clamp(1, 28));
            let first = today.first_of_month();
            let candidate = midnight(first) + seconds((day - 1) * DAY + time);

            if candidate > after {
                return candidate;
            }

            let next_month = first.checked_add(1.month()).unwrap_or(first);

            midnight(next_month) + seconds((day - 1) * DAY + time)
        }
    }
}

/// The period a report sent at `at` (default now) covers: the previous whole day, the week
/// ending on the report's weekday, or the previous calendar month, in UTC.
pub fn resolve_scheduled_report_period(report: &ScheduledReport, at: Option<Timestamp>) -> ReportPeriod {
    let at = at.unwrap_or_else(|| laravel::now().timestamp());
    let today = utc_date(at);

    match report.cadence {
        ScheduledReportCadence::Daily => {
            let ends_at = midnight(today);

            ReportPeriod {
                starts_at: ends_at - seconds(DAY),
                ends_at,
            }
        }
        ScheduledReportCadence::Weekly => {
            let weekday = i8::try_from(report.weekday.unwrap_or(1).clamp(1, 7)).unwrap_or(1);
            let mut ends_at = midnight(today);

            for _ in 0..7 {
                if utc_date(ends_at).weekday().to_monday_one_offset() == weekday {
                    break;
                }

                ends_at = ends_at - seconds(DAY);
            }

            ReportPeriod {
                starts_at: ends_at - seconds(7 * DAY),
                ends_at,
            }
        }
        ScheduledReportCadence::Monthly => {
            let first = today.first_of_month();
            let previous = first.checked_sub(1.month()).unwrap_or(first);

            ReportPeriod {
                starts_at: midnight(previous),
                ends_at: midnight(first),
            }
        }
    }
}

/// The monitors a report covers, by name: every monitor, the ones picked, or any with one of
/// the report's tags. A tag-scoped report without tags covers none.
pub async fn resolve_scheduled_report_monitors(report: &ScheduledReport) -> laravel::Result<Vec<Monitor>> {
    let query = Monitor::query()
        .filter(Monitor::not_deleted())
        .order_by(Monitor::name.asc());

    match report.scope {
        ScheduledReportScope::All => query.get().await,
        ScheduledReportScope::Monitors => {
            let ids = report.monitors().query().pluck(Monitor::id).await?;

            query.filter(Monitor::id.is_in(ids)).get().await
        }
        ScheduledReportScope::Tags => {
            let Some(tagged) = report
                .tag_list()
                .iter()
                .map(|tag| Monitor::tagged(tag))
                .reduce(|any: Condition, tag| any | tag)
            else {
                return Ok(Vec::new());
            };

            query.filter(tagged).get().await
        }
    }
}

pub(super) fn utc_date(at: Timestamp) -> Date {
    at.to_zoned_datetime(TimeZone::UTC).date()
}

pub(super) fn midnight(date: Date) -> Timestamp {
    date.at(0, 0, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

fn seconds(seconds: i64) -> SignedDuration {
    SignedDuration::from_secs(seconds)
}

/// `HH:MM` as seconds after midnight, read the way PHP's `(int)` casts and Carbon's `setTime`
/// overflow would read it.
fn send_time_seconds(send_time: &str) -> i64 {
    let mut parts = send_time.splitn(2, ':');
    let hour = php_int(parts.next().unwrap_or("0"));
    let minute = php_int(parts.next().unwrap_or("0"));

    hour * 3600 + minute * 60
}

fn php_int(value: &str) -> i64 {
    let value = value.trim();
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

    sign * digits.parse::<i64>().unwrap_or(0)
}
