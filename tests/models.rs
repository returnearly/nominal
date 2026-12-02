use app::enums::{
    IncidentImpact, IncidentStatus, IpFamily, MonitorStatus, MonitorType, NotificationChannelType,
    ScheduledReportCadence, ScheduledReportScope, ScheduledReportType,
};
use app::models::{
    CheckResult, ConditionResult, Incident, IncidentUpdate, Monitor, NotificationChannel, Probe, ScheduledReport,
    StatusPage, StatusPageMonitor,
};
use laravel::db::{self, Json};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name,
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await
}

#[laravel::test]
async fn monitors_round_trip_encrypted_fields_tags_and_enum_defaults(_app: Application) -> laravel::Result<()> {
    let tags = Json(vec!["api".to_string(), "prod".to_string()]);
    let created = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
        tags,
        request_headers: r#"{"X-Token":"secret"}"#,
        proxy_url: "http://proxy.internal:3128",
    })
    .await?;

    let monitor = Monitor::find(created.id).await?.unwrap();

    assert_eq!(monitor.status, MonitorStatus::Pending);
    assert_eq!(monitor.ip_family, IpFamily::Any);
    assert_eq!(monitor.interval_seconds, 60);
    assert!(monitor.enabled && monitor.follow_redirects && monitor.verify_tls);
    assert_eq!(monitor.tag_list(), ["api", "prod"]);
    assert_eq!(monitor.headers().get("X-Token").map(String::as_str), Some("secret"));
    assert_eq!(
        monitor.outbound_request_headers().get("User-Agent").map(String::as_str),
        Some("Nominal")
    );
    assert_eq!(monitor.outbound_proxy_url(), Some("http://proxy.internal:3128"));

    let stored: (String, String) = db::table("monitors")
        .select(["type", "request_headers"])
        .first()
        .await?
        .unwrap();
    assert_eq!(stored.0, "http");
    assert!(!stored.1.contains("secret"));

    assert_eq!(Monitor::query().filter(Monitor::tagged("prod")).count().await?, 1);
    assert_eq!(Monitor::query().filter(Monitor::tagged("staging")).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn soft_deleted_monitors_drop_out_of_related_monitor_lists(_app: Application) -> laravel::Result<()> {
    let probe = create!(Probe {
        slug: "local",
        name: "Local",
        queue: "checks-local"
    })
    .await?;
    let mut gone = monitor("Gone").await?;
    let kept = monitor("Kept").await?;
    probe.monitors().attach([&gone, &kept]).await?;

    gone.soft_delete().await?;

    let monitors = probe.monitors().get().await?;
    assert_eq!(monitors.len(), 1);
    assert_eq!(monitors[0].id, kept.id);
    assert!(gone.is_trashed());
    assert_eq!(Monitor::query().filter(Monitor::not_deleted()).count().await?, 1);
    assert!(Probe::query().filter(Probe::defaults()).first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn notification_channel_pivots_start_with_php_alerting_defaults(_app: Application) -> laravel::Result<()> {
    let monitor = monitor("API").await?;
    let channel = create!(NotificationChannel {
        name: "Ops",
        channel_type: NotificationChannelType::Browser,
        config: r#"{"to":"ops@example.com","port":587}"#,
    })
    .await?;

    monitor.notification_channels().attach(&channel).await?;

    let attached = monitor.notification_channels().joined().get().await?;
    let pivot = &attached[0].join;
    assert_eq!(attached[0].channel_type, NotificationChannelType::Browser);
    assert_eq!(attached[0].setting("to").as_deref(), Some("ops@example.com"));
    assert_eq!(attached[0].setting("port").as_deref(), Some("587"));
    assert_eq!((pivot.failure_threshold, pivot.success_threshold), (3, 2));
    assert!(pivot.send_on_resolved && !pivot.triggered);

    let stored: String = db::table("notification_channels").value("type").await?.unwrap();
    assert_eq!(stored, "web_push");

    Ok(())
}

#[laravel::test]
async fn status_pages_incidents_reports_and_results_persist(_app: Application) -> laravel::Result<()> {
    let monitor = monitor("API").await?;

    let result = create!(CheckResult {
        monitor: &monitor,
        checked_at: laravel::now(),
        success: true,
        condition_results: Json(vec![ConditionResult {
            expression: "[STATUS] == 200".into(),
            passed: true,
            actual: 200.into(),
        }]),
    })
    .await?;
    let result = CheckResult::find(result.id).await?.unwrap();
    assert!(result.probe_id.is_none());
    assert_eq!(result.condition_result_list()[0].expression, "[STATUS] == 200");

    let page = create!(StatusPage {
        name: "Public",
        slug: "public"
    })
    .await?;
    create!(StatusPageMonitor {
        status_page: &page,
        monitor: &monitor
    })
    .await?;
    assert_eq!(page.monitors().get().await?.len(), 1);

    let incident = create!(Incident {
        status_page: &page,
        title: "Outage",
        status: IncidentStatus::Investigating,
        impact: IncidentImpact::Major,
        started_at: laravel::now(),
    })
    .await?;
    create!(IncidentUpdate {
        incident: &incident,
        status: IncidentStatus::Investigating,
        message: "Looking into it",
        posted_at: laravel::now(),
    })
    .await?;
    assert!(incident.is_active());
    assert_eq!(incident.updates().get().await?.len(), 1);
    assert_eq!(Incident::query().filter(Incident::unresolved()).count().await?, 1);

    let recipients = Json(vec!["ops@example.com".to_string()]);
    let report = create!(ScheduledReport {
        name: "Weekly uptime",
        report_type: ScheduledReportType::Uptime,
        cadence: ScheduledReportCadence::Weekly,
        send_time: "08:00",
        weekday: 3,
        scope: ScheduledReportScope::All,
        recipients,
    })
    .await?;
    assert_eq!(report.schedule_label(), "Weekly on Wednesday at 08:00");
    assert_eq!(*report.recipients, ["ops@example.com"]);

    Ok(())
}
