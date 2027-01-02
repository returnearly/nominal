use app::actions::{
    compute_uptime_report, next_scheduled_report_run, resolve_scheduled_report_monitors,
    resolve_scheduled_report_period, send_due_scheduled_reports,
};
use app::enums::{
    AggregateGranularity, MonitorType, ScheduledReportCadence, ScheduledReportScope, ScheduledReportType,
};
use app::mail::ScheduledReportMail;
use app::models::{CheckAggregate, CheckResult, Monitor, ScheduledReport};
use laravel::db::Json;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

async fn report(
    cadence: ScheduledReportCadence,
    weekday: Option<i32>,
    day_of_month: Option<i32>,
) -> laravel::Result<ScheduledReport> {
    create!(ScheduledReport {
        name: "Weekly uptime",
        enabled: true,
        report_type: ScheduledReportType::Uptime,
        cadence,
        send_time: "09:00",
        weekday,
        day_of_month,
        scope: ScheduledReportScope::All,
        recipients: Json(vec!["ops@example.com".to_string()]),
    })
    .await
}

async fn monitor(name: &str, retention_days: i32, tags: &[&str]) -> laravel::Result<Monitor> {
    let tags: Vec<String> = tags.iter().map(ToString::to_string).collect();

    create!(Monitor {
        name,
        monitor_type: MonitorType::Http,
        target: "https://example.com",
        retention_days,
        tags: Some(Json(tags)),
    })
    .await
}

async fn check(monitor: &Monitor, checked_at: &str, success: bool) -> laravel::Result<CheckResult> {
    create!(CheckResult {
        monitor_id: monitor.id,
        checked_at: at(checked_at),
        success,
    })
    .await
}

#[laravel::test]
async fn next_runs_follow_each_cadence(_app: Application) -> laravel::Result<()> {
    let wednesday_morning = at("2026-12-02T08:00:00Z");
    let wednesday_noon = at("2026-12-02T12:00:00Z");

    let daily = report(ScheduledReportCadence::Daily, None, None).await?;
    assert_eq!(
        next_scheduled_report_run(&daily, Some(wednesday_morning)),
        at("2026-12-02T09:00:00Z")
    );
    assert_eq!(
        next_scheduled_report_run(&daily, Some(wednesday_noon)),
        at("2026-12-03T09:00:00Z")
    );

    let monday = report(ScheduledReportCadence::Weekly, Some(1), None).await?;
    assert_eq!(
        next_scheduled_report_run(&monday, Some(wednesday_noon)),
        at("2026-12-07T09:00:00Z")
    );

    let wednesday = report(ScheduledReportCadence::Weekly, Some(3), None).await?;
    assert_eq!(
        next_scheduled_report_run(&wednesday, Some(wednesday_morning)),
        at("2026-12-02T09:00:00Z")
    );
    assert_eq!(
        next_scheduled_report_run(&wednesday, Some(wednesday_noon)),
        at("2026-12-09T09:00:00Z")
    );

    let fifth = report(ScheduledReportCadence::Monthly, None, Some(5)).await?;
    assert_eq!(
        next_scheduled_report_run(&fifth, Some(wednesday_noon)),
        at("2026-12-05T09:00:00Z")
    );

    let first = report(ScheduledReportCadence::Monthly, None, Some(1)).await?;
    assert_eq!(
        next_scheduled_report_run(&first, Some(wednesday_noon)),
        at("2027-01-01T09:00:00Z")
    );

    Ok(())
}

#[laravel::test]
async fn periods_cover_the_previous_day_week_or_month(_app: Application) -> laravel::Result<()> {
    let wednesday = at("2026-12-02T12:00:00Z");

    let daily = report(ScheduledReportCadence::Daily, None, None).await?;
    let period = resolve_scheduled_report_period(&daily, Some(wednesday));
    assert_eq!(
        (period.starts_at, period.ends_at),
        (at("2026-12-01T00:00:00Z"), at("2026-12-02T00:00:00Z"))
    );
    assert_eq!(period.label(), "Dec 1, 2026–Dec 2, 2026");

    let weekly = report(ScheduledReportCadence::Weekly, Some(1), None).await?;
    let period = resolve_scheduled_report_period(&weekly, Some(wednesday));
    assert_eq!(
        (period.starts_at, period.ends_at),
        (at("2026-11-23T00:00:00Z"), at("2026-11-30T00:00:00Z"))
    );

    let monthly = report(ScheduledReportCadence::Monthly, None, Some(1)).await?;
    let period = resolve_scheduled_report_period(&monthly, Some(wednesday));
    assert_eq!(
        (period.starts_at, period.ends_at),
        (at("2026-11-01T00:00:00Z"), at("2026-12-01T00:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn reports_resolve_monitors_by_scope(_app: Application) -> laravel::Result<()> {
    monitor("API", 30, &["prod"]).await?;
    let web = monitor("Web", 30, &["staging"]).await?;
    let mut deleted = monitor("Old", 30, &["prod"]).await?;
    deleted.soft_delete().await?;

    let mut report = report(ScheduledReportCadence::Daily, None, None).await?;
    let names = |monitors: Vec<Monitor>| monitors.into_iter().map(|monitor| monitor.name).collect::<Vec<_>>();
    assert_eq!(names(resolve_scheduled_report_monitors(&report).await?), ["API", "Web"]);

    report.scope = ScheduledReportScope::Tags;
    report.tags = Some(Json(vec!["prod".into()]));
    assert_eq!(names(resolve_scheduled_report_monitors(&report).await?), ["API"]);

    report.tags = None;
    assert!(resolve_scheduled_report_monitors(&report).await?.is_empty());

    report.scope = ScheduledReportScope::Monitors;
    report.monitors().sync(vec![web.id, deleted.id]).await?;
    assert_eq!(names(resolve_scheduled_report_monitors(&report).await?), ["Web"]);

    Ok(())
}

#[laravel::test]
async fn uptime_reports_combine_results_and_day_aggregates(_app: Application) -> laravel::Result<()> {
    let api = monitor("API", 30, &[]).await?;
    let cache = monitor("Cache", 30, &[]).await?;
    monitor("Web", 1, &[]).await?;

    check(&api, "2026-11-30T23:00:00Z", true).await?;
    check(&api, "2026-12-01T01:00:00Z", true).await?;
    check(&api, "2026-12-01T02:00:00Z", false).await?;
    check(&api, "2026-12-01T03:00:00Z", true).await?;
    check(&api, "2026-12-01T04:00:00Z", true).await?;
    create!(CheckAggregate {
        monitor_id: cache.id,
        period_start: at("2026-12-01T00:00:00Z"),
        granularity: AggregateGranularity::Day,
        up_count: 9,
        down_count: 1,
    })
    .await?;

    let report = report(ScheduledReportCadence::Daily, None, None).await?;
    let summary = compute_uptime_report(&report, Some(at("2026-12-02T12:00:00Z"))).await?;

    let rows: Vec<_> = summary
        .rows
        .iter()
        .map(|row| (row.name.as_str(), row.uptime_percent, row.downtime_seconds, row.outages))
        .collect();
    assert_eq!(
        rows,
        [
            ("API", Some(75.0), Some(21_600), 1),
            ("Cache", Some(90.0), Some(8_640), 0),
            ("Web", None, None, 0),
        ]
    );
    assert_eq!(summary.uptime_percent, Some(85.7143));
    assert_eq!(summary.downtime_seconds, Some(12_343));
    assert_eq!(summary.outages, 1);
    assert_eq!(
        summary.note.as_deref(),
        Some("Outages are counted from Dec 1, 2026; earlier checks were pruned.")
    );

    let view = summary.view_data();
    assert_eq!(view.uptime, "85.714%");
    assert_eq!(view.downtime, "3h 25m");
    assert_eq!(view.rows[2].uptime, "no data");

    Ok(())
}

#[laravel::test]
async fn due_reports_are_mailed_and_rescheduled(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-02T12:00:00Z"));
    let mail = mail::fake();
    let now = at("2026-12-02T12:00:00Z");

    let mut due = report(ScheduledReportCadence::Daily, None, None).await?;
    update!(due {
        name: "Daily uptime",
        next_run_at: Some(now - SignedDuration::from_secs(60)),
    })
    .await?;

    let mut empty = report(ScheduledReportCadence::Daily, None, None).await?;
    update!(empty {
        recipients: Json(Vec::<String>::new()),
        next_run_at: Some(now - SignedDuration::from_secs(30)),
    })
    .await?;

    let mut later = report(ScheduledReportCadence::Daily, None, None).await?;
    update!(later {
        next_run_at: Some(now + SignedDuration::from_secs(60)),
    })
    .await?;

    let mut disabled = report(ScheduledReportCadence::Daily, None, None).await?;
    update!(disabled {
        enabled: false,
        next_run_at: Some(now - SignedDuration::from_secs(60)),
    })
    .await?;

    assert_eq!(send_due_scheduled_reports().await?, 2);

    mail.assert_sent_times::<ScheduledReportMail>(1);
    mail.assert_sent_where::<ScheduledReportMail>(|sent| {
        sent.has_to("ops@example.com") && sent.subject() == "Daily uptime: Dec 1, 2026–Dec 2, 2026"
    });

    let due = ScheduledReport::find(due.id).await?.unwrap();
    assert_eq!(due.last_sent_at, Some(now));
    assert_eq!(due.last_error, None);
    assert_eq!(due.next_run_at, Some(at("2026-12-03T09:00:00Z")));

    let empty = ScheduledReport::find(empty.id).await?.unwrap();
    assert_eq!(empty.last_sent_at, None);
    assert_eq!(empty.last_error.as_deref(), Some("Add at least one recipient."));
    assert_eq!(empty.next_run_at, Some(at("2026-12-03T09:00:00Z")));

    let later = ScheduledReport::find(later.id).await?.unwrap();
    assert_eq!(later.last_sent_at, None);

    let disabled = ScheduledReport::find(disabled.id).await?.unwrap();
    assert_eq!(disabled.last_sent_at, None);

    Ok(())
}
