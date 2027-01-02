use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use super::list::{ListQuery, both};
use super::{FormErrors, PER_PAGE, all_tags, choices, known_monitors, monitor_choices, toast, toast_error};
use crate::actions::{ScheduledReportInput, save_scheduled_report, send_scheduled_report};
use crate::enums::{ScheduledReportCadence, ScheduledReportScope, ScheduledReportType};
use crate::models::{Monitor, ScheduledReport};

#[derive(Serialize)]
struct ReportRow {
    id: Uuid,
    name: String,
    enabled: bool,
    cadence: ScheduledReportCadence,
    schedule: String,
    scope: &'static str,
    recipients: Vec<String>,
    next_run_at: Option<Timestamp>,
    last_sent_at: Option<Timestamp>,
    last_error: Option<String>,
}

pub async fn index(Query(filters): Query<ListQuery>) -> laravel::Result<Page> {
    let sort = filters.sort(&["name", "next_run_at"], ("name", false));

    let reports = ScheduledReport::query()
        .filter(filters.search().map(|q| ScheduledReport::name.contains(q)))
        .order_by(sort.order(match sort.column {
            "next_run_at" => both!(ScheduledReport::next_run_at),
            _ => both!(ScheduledReport::name),
        }))
        .order_by(sort.order(both!(ScheduledReport::id)))
        .paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(|report| ReportRow {
            id: report.id,
            schedule: report.schedule_label(),
            name: report.name,
            enabled: report.enabled,
            cadence: report.cadence,
            scope: report.scope.label(),
            recipients: report.recipients.0,
            next_run_at: report.next_run_at,
            last_sent_at: report.last_sent_at,
            last_error: report.last_error,
        });

    Ok(inertia::render("ScheduledReports/Index", props! { reports, filters }))
}

#[derive(Serialize)]
struct ReportForm {
    id: Option<Uuid>,
    name: String,
    enabled: bool,
    #[serde(rename = "type")]
    report_type: ScheduledReportType,
    cadence: ScheduledReportCadence,
    send_time: String,
    weekday: i32,
    day_of_month: i32,
    scope: ScheduledReportScope,
    tags: Vec<String>,
    recipients: Vec<String>,
    monitor_ids: Vec<Uuid>,
}

pub async fn create() -> laravel::Result<Page> {
    form_page(ReportForm {
        id: None,
        name: String::new(),
        enabled: true,
        report_type: ScheduledReportType::Uptime,
        cadence: ScheduledReportCadence::Weekly,
        send_time: "08:00".into(),
        weekday: 1,
        day_of_month: 1,
        scope: ScheduledReportScope::All,
        tags: Vec::new(),
        recipients: Vec::new(),
        monitor_ids: Vec::new(),
    })
    .await
}

pub async fn edit(scheduled_report: ScheduledReport) -> laravel::Result<Page> {
    let report = scheduled_report;

    form_page(ReportForm {
        id: Some(report.id),
        monitor_ids: report.monitors().query().pluck(Monitor::id).await?,
        tags: report.tag_list().to_vec(),
        name: report.name,
        enabled: report.enabled,
        report_type: report.report_type,
        cadence: report.cadence,
        send_time: report.send_time,
        weekday: report.weekday.unwrap_or(1),
        day_of_month: report.day_of_month.unwrap_or(1),
        scope: report.scope,
        recipients: report.recipients.0,
    })
    .await
}

async fn form_page(report: ReportForm) -> laravel::Result<Page> {
    Ok(inertia::render(
        "ScheduledReports/Form",
        props! {
            report,
            monitors => monitor_choices().await?,
            tags => all_tags().await?,
            types => choices(ScheduledReportType::ALL, ScheduledReportType::as_str, ScheduledReportType::label),
            cadences => choices(ScheduledReportCadence::ALL, ScheduledReportCadence::as_str, ScheduledReportCadence::label),
            scopes => choices(ScheduledReportScope::ALL, ScheduledReportScope::as_str, ScheduledReportScope::label),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreReport {
    #[validate(required, max_length(255))]
    name: String,
    #[serde(default)]
    enabled: bool,
    #[serde(rename = "type")]
    report_type: Option<ScheduledReportType>,
    #[validate(required)]
    cadence: ScheduledReportCadence,
    #[validate(required)]
    send_time: String,
    weekday: Option<i32>,
    day_of_month: Option<i32>,
    #[validate(required)]
    scope: ScheduledReportScope,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    recipients: Vec<String>,
    #[serde(default)]
    monitor_ids: Vec<Uuid>,
}

impl StoreReport {
    async fn input(self) -> laravel::Result<ScheduledReportInput> {
        Ok(ScheduledReportInput {
            name: Some(self.name),
            enabled: Some(self.enabled),
            report_type: self.report_type,
            cadence: Some(self.cadence),
            send_time: Some(self.send_time),
            weekday: self.weekday,
            day_of_month: self.day_of_month,
            scope: Some(self.scope),
            tags: Some(Some(self.tags)),
            recipients: Some(self.recipients),
            monitor_ids: Some(known_monitors(self.monitor_ids).await?),
        })
    }
}

pub async fn store(Valid(form): Valid<StoreReport>) -> laravel::Result<Redirect> {
    save_scheduled_report(form.input().await?, None).await.for_form()?;

    toast("Report created.", redirect!(index))
}

pub async fn update(scheduled_report: ScheduledReport, Valid(form): Valid<StoreReport>) -> laravel::Result<Redirect> {
    save_scheduled_report(form.input().await?, Some(scheduled_report))
        .await
        .for_form()?;

    toast("Report saved.", redirect!(index))
}

pub async fn destroy(scheduled_report: ScheduledReport) -> laravel::Result<Redirect> {
    scheduled_report.delete().await?;

    toast("Report deleted.", redirect!(index))
}

/// Sends a report without moving its next scheduled run.
pub async fn send_now(mut scheduled_report: ScheduledReport) -> laravel::Result<Redirect> {
    send_scheduled_report(&mut scheduled_report, false).await?;

    match scheduled_report.last_error {
        Some(error) => toast_error(format!("The report wasn't sent: {error}"), Redirect::back()),
        None => toast("Report sent.", Redirect::back()),
    }
}
