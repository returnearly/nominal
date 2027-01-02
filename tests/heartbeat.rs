use app::actions::{MonitorInput, save_monitor};
use app::enums::{MonitorStatus, MonitorType};
use app::models::{CheckResult, Monitor};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn heartbeat(token: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Nightly backup",
        monitor_type: MonitorType::Heartbeat,
        target: format!("/api/heartbeat/{token}"),
        heartbeat_token: token,
        interval_seconds: 3600,
    })
    .await
}

#[laravel::test]
async fn a_heartbeat_ping_records_a_check(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let monitor = heartbeat("abc123").await?;

    let response = app
        .post("/api/heartbeat/abc123?latency=250")
        .await
        .assert_ok()
        .assert_json_path("ok", true)
        .assert_json_path("success", true)
        .json();

    let monitor = Monitor::find(monitor.id).await?.unwrap();
    assert_eq!(monitor.status, MonitorStatus::Up);
    assert_eq!(monitor.last_heartbeat_at, Some(laravel::now().timestamp()));

    let check = CheckResult::find(response["id"].as_str().unwrap().parse::<laravel::str::Uuid>().unwrap())
        .await?
        .unwrap();
    assert_eq!(check.monitor_id, monitor.id);
    assert!(check.success);
    assert_eq!(check.latency_ms, Some(250));

    Ok(())
}

#[laravel::test]
async fn start_and_error_signals(app: Application) -> laravel::Result<()> {
    let monitor = heartbeat("job-token").await?;

    app.get("/api/heartbeat/job-token/start")
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "started": true }));

    let started = Monitor::find(monitor.id).await?.unwrap();
    assert!(started.heartbeat_started_at.is_some());

    app.post("/api/heartbeat/job-token/error")
        .json(json!({ "ping": "12" }))
        .await
        .assert_ok()
        .assert_json_path("success", false);

    let failed = Monitor::find(monitor.id).await?.unwrap();
    assert!(failed.heartbeat_started_at.is_none());
    assert_eq!(failed.status, MonitorStatus::Down);

    Ok(())
}

#[laravel::test]
async fn heartbeats_by_slug_and_unknown_keys(app: Application) -> laravel::Result<()> {
    let mut monitor = heartbeat("slug-token").await?;
    update!(monitor {
        heartbeat_slug: "nightly-backup",
        heartbeat_slug_enabled: true,
    })
    .await?;

    app.get("/api/heartbeat/Nightly-Backup").await.assert_ok();
    app.get("/api/heartbeat/missing").await.assert_not_found();
    app.get("/api/heartbeat/slug-token/unknown").await.assert_not_found();
    app.get("/api/heartbeat/-bad").await.assert_not_found();

    update!(monitor {
        status: MonitorStatus::Paused
    })
    .await?;
    app.get("/api/heartbeat/slug-token")
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "paused": true }));

    update!(monitor { enabled: false }).await?;
    app.get("/api/heartbeat/slug-token").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn grace_periods_extend_the_deadline_and_deleted_slugs_are_reusable(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let input = MonitorInput {
        name: Some("Backup".into()),
        monitor_type: Some(MonitorType::Heartbeat),
        interval_seconds: Some(3600),
        heartbeat_grace_seconds: Some(600),
        heartbeat_slug: Some(Some("backup".into())),
        heartbeat_slug_enabled: Some(true),
        ..MonitorInput::default()
    };
    let after = |seconds| Some(laravel::now().timestamp() + laravel::time::SignedDuration::from_secs(seconds));

    let monitor = Box::pin(save_monitor(input.clone(), None)).await?;
    assert_eq!(monitor.next_check_at, after(4200));

    app.post("/api/heartbeat/backup").await.assert_ok();
    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.next_check_at, after(4200));

    let change = MonitorInput {
        heartbeat_grace_seconds: Some(60),
        ..MonitorInput::default()
    };
    let mut monitor = Box::pin(save_monitor(change, Some(monitor))).await?;
    assert_eq!(monitor.next_check_at, after(3660));

    assert!(Box::pin(save_monitor(input.clone(), None)).await.is_err());
    monitor.soft_delete().await?;
    let replacement = Box::pin(save_monitor(input, None)).await?;
    assert_eq!(replacement.heartbeat_slug.as_deref(), Some("backup"));

    Ok(())
}
