use app::actions::{
    MaintenanceWindowInput, cancel_maintenance_window, end_maintenance_window, end_monitor_maintenance,
    save_maintenance_window, start_monitor_maintenance,
};
use app::enums::{MonitorStatus, MonitorType};
use app::models::{MaintenanceWindow, Monitor};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn in_seconds(seconds: i64) -> Timestamp {
    now() + SignedDuration::from_secs(seconds)
}

async fn monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name,
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await
}

fn error_text(error: &laravel::Error) -> String {
    format!("{error:?}")
}

#[laravel::test]
async fn saving_a_window_validates_its_fields(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let error = save_maintenance_window(
        MaintenanceWindowInput {
            title: Some("Upgrade".into()),
            starts_at: Some(now()),
            ends_at: Some(Some(now())),
            applies_to_all: Some(true),
            ..Default::default()
        },
        None,
    )
    .await
    .unwrap_err();
    assert!(error_text(&error).contains("The end time must be after the start time."));

    let error = save_maintenance_window(
        MaintenanceWindowInput {
            title: Some("  ".into()),
            applies_to_all: Some(true),
            ..Default::default()
        },
        None,
    )
    .await
    .unwrap_err();
    assert!(error_text(&error).contains("A title is required."));

    let error = save_maintenance_window(
        MaintenanceWindowInput {
            title: Some("Upgrade".into()),
            ..Default::default()
        },
        None,
    )
    .await
    .unwrap_err();
    assert!(error_text(&error).contains("Select at least one monitor, or apply this window to all monitors."));
    assert_eq!(error.status(), 422);

    Ok(())
}

#[laravel::test]
async fn windows_for_all_monitors_drop_their_monitor_list(_app: Application) -> laravel::Result<()> {
    let api = monitor("API").await?;
    let web = monitor("Web").await?;

    let window = save_maintenance_window(
        MaintenanceWindowInput {
            title: Some("Upgrade".into()),
            message: Some(Some("Back soon".into())),
            monitor_ids: Some(vec![api.id, web.id]),
            ..Default::default()
        },
        None,
    )
    .await?;
    assert_eq!(window.monitors().query().count().await?, 2);
    assert!(web.is_under_maintenance().await?);

    let window = save_maintenance_window(
        MaintenanceWindowInput {
            applies_to_all: Some(true),
            ..Default::default()
        },
        Some(window),
    )
    .await?;
    assert_eq!(window.title, "Upgrade");
    assert_eq!(window.message.as_deref(), Some("Back soon"));
    assert_eq!(window.monitors().query().count().await?, 0);

    let other = monitor("Other").await?;
    assert_eq!(other.effective_status().await?, MonitorStatus::Maintenance);

    Ok(())
}

#[laravel::test]
async fn ending_a_monitors_maintenance_spares_shared_windows(_app: Application) -> laravel::Result<()> {
    let api = monitor("API").await?;
    let web = monitor("Web").await?;

    let own = start_monitor_maintenance(&api, MaintenanceWindowInput::default()).await?;
    assert_eq!(own.title, "Maintenance");

    let shared = save_maintenance_window(
        MaintenanceWindowInput {
            title: Some("Shared".into()),
            monitor_ids: Some(vec![api.id, web.id]),
            ..Default::default()
        },
        None,
    )
    .await?;

    end_monitor_maintenance(&api).await?;

    let own = MaintenanceWindow::find(own.id).await?.unwrap();
    assert!(own.ends_at.is_some_and(|ends_at| ends_at <= now()));
    assert!(!api.is_under_maintenance().await?);
    assert!(web.is_under_maintenance().await?);
    assert_eq!(shared.monitors().query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn ending_a_scheduled_window_cancels_it(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let api = monitor("API").await?;
    let scheduled = start_monitor_maintenance(
        &api,
        MaintenanceWindowInput {
            starts_at: Some(in_seconds(3600)),
            ..Default::default()
        },
    )
    .await?;

    let ended = end_maintenance_window(scheduled).await?;
    assert_eq!(ended.cancelled_at, Some(now()));
    assert_eq!(ended.ends_at, None);

    app.travel(1.minutes());
    let ended = end_maintenance_window(ended).await?;
    assert_eq!(ended.cancelled_at, Some(now() - SignedDuration::from_secs(60)));

    let cancelled = cancel_maintenance_window(ended).await?;
    assert_eq!(cancelled.cancelled_at, Some(now() - SignedDuration::from_secs(60)));

    Ok(())
}
