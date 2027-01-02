use std::time::Duration;

use app::actions::{
    CheckMonitor, CheckTransports, dispatch_due_checks, dispatch_monitor_check, pause_monitor, receive_heartbeat,
    record_check_result, resume_monitor, start_monitor_maintenance,
};
use app::checking::{ProbeResult, SocketOutcome, TcpTransport};
use app::enums::{HeartbeatSignal, IpFamily, MonitorStatus, MonitorType};
use app::events::{CheckCompleted, MonitorStatusUpdated};
use app::jobs::RunCheck;
use app::models::{CheckResult, Monitor, Probe};
use async_trait::async_trait;
use laravel::broadcast;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn ago(seconds: i64) -> Timestamp {
    now() - SignedDuration::from_secs(seconds)
}

async fn monitor(name: &str, monitor_type: MonitorType) -> laravel::Result<Monitor> {
    create!(Monitor {
        name,
        monitor_type,
        target: "db.internal:5432",
        next_check_at: ago(1),
    })
    .await
}

async fn probe(slug: &str, enabled: bool) -> laravel::Result<Probe> {
    create!(Probe {
        slug,
        name: slug,
        queue: format!("checks-{slug}"),
        enabled,
    })
    .await
}

fn failure() -> ProbeResult {
    ProbeResult {
        success: false,
        message: Some("Connection refused".into()),
        ..ProbeResult::default()
    }
}

fn success() -> ProbeResult {
    ProbeResult {
        success: true,
        connected: true,
        latency_ms: Some(12),
        ..ProbeResult::default()
    }
}

#[laravel::test]
async fn recording_moves_counters_and_status(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let broadcasts = broadcast::fake();
    let mut monitor = monitor("DB", MonitorType::Tcp).await?;

    let result = record_check_result(&mut monitor, None, &success()).await?.unwrap();

    assert_eq!(result.latency_ms, Some(12));
    assert_eq!(monitor.status, MonitorStatus::Up);
    assert_eq!((monitor.consecutive_successes, monitor.consecutive_failures), (1, 0));
    assert_eq!(monitor.last_checked_at, Some(now()));
    assert_eq!(monitor.last_status_changed_at, Some(now()));
    assert_eq!(monitor.next_check_at, Some(now() + SignedDuration::from_secs(60)));

    let channels = [
        "private-monitors".to_string(),
        format!("private-monitors.{}", monitor.id),
    ];
    broadcasts.assert_broadcasted_where::<CheckCompleted>(|event| {
        event.channels == channels && event.payload["success"] == true && event.payload["latency_ms"] == 12
    });
    broadcasts.assert_broadcasted_where::<MonitorStatusUpdated>(|event| {
        event.channels == channels && event.payload["status"] == "up" && event.payload["previous_status"] == "pending"
    });

    app.travel(30.seconds());
    record_check_result(&mut monitor, None, &success()).await?;
    assert_eq!(monitor.consecutive_successes, 2);
    assert_eq!(monitor.last_status_changed_at, Some(ago(30)));
    broadcasts.assert_broadcasted_times::<MonitorStatusUpdated>(1);

    record_check_result(&mut monitor, None, &failure()).await?;
    assert_eq!(monitor.status, MonitorStatus::Down);
    assert_eq!((monitor.consecutive_successes, monitor.consecutive_failures), (0, 1));
    assert_eq!(monitor.last_status_changed_at, Some(now()));
    broadcasts.assert_broadcasted_times::<MonitorStatusUpdated>(2);
    broadcasts.assert_broadcasted_times::<CheckCompleted>(3);

    let stored = Monitor::find(monitor.id).await?.unwrap();
    assert_eq!(stored.status, MonitorStatus::Down);
    assert_eq!(stored.consecutive_failures, 1);

    Ok(())
}

#[laravel::test]
async fn status_broadcasts_report_maintenance(_app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let mut monitor = monitor("DB", MonitorType::Tcp).await?;
    start_monitor_maintenance(&monitor, Default::default()).await?;

    record_check_result(&mut monitor, None, &failure()).await?;

    assert_eq!(monitor.status, MonitorStatus::Down);
    broadcasts.assert_broadcasted_where::<MonitorStatusUpdated>(|event| event.payload["status"] == "maintenance");

    Ok(())
}

#[laravel::test]
async fn dispatches_due_monitors_to_each_enabled_probe(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let queue = queue::fake();
    let east = probe("east", true).await?;
    let west = probe("west", true).await?;
    let off = probe("off", false).await?;

    let due = monitor("Due", MonitorType::Tcp).await?;
    due.probes().attach([&east, &west, &off]).await?;

    let later = create!(Monitor {
        name: "Later",
        monitor_type: MonitorType::Tcp,
        target: "db.internal:5432",
        next_check_at: now() + SignedDuration::from_secs(30),
    })
    .await?;
    later.probes().attach(&east).await?;

    let mut paused = monitor("Paused", MonitorType::Tcp).await?;
    paused.probes().attach(&east).await?;
    update!(paused {
        status: MonitorStatus::Paused
    })
    .await?;

    let mut deleted = monitor("Deleted", MonitorType::Tcp).await?;
    deleted.probes().attach(&east).await?;
    deleted.soft_delete().await?;

    let heartbeat = monitor("Cron", MonitorType::Heartbeat).await?;

    let mut running = monitor("Running cron", MonitorType::Heartbeat).await?;
    update!(running {
        heartbeat_started_at: ago(10)
    })
    .await?;

    assert_eq!(dispatch_due_checks().await?, 3);

    queue.assert_pushed_times::<RunCheck>(3);
    queue.assert_pushed_where::<RunCheck>(|job| {
        job.monitor_id == due.id && job.probe_id == Some(east.id) && job.queue() == "checks-east"
    });
    queue.assert_pushed_where::<RunCheck>(|job| {
        job.monitor_id == due.id && job.probe_id == Some(west.id) && job.queue() == "checks-west"
    });
    queue.assert_pushed_where::<RunCheck>(|job| {
        job.monitor_id == heartbeat.id && job.probe_id.is_none() && job.queue() == "heartbeats"
    });

    let next = now() + SignedDuration::from_secs(60);
    assert_eq!(Monitor::find(due.id).await?.unwrap().next_check_at, Some(next));
    assert_eq!(Monitor::find(heartbeat.id).await?.unwrap().next_check_at, Some(next));
    assert_eq!(Monitor::find(running.id).await?.unwrap().next_check_at, Some(ago(1)));

    Ok(())
}

#[laravel::test]
async fn dispatches_a_saved_monitor_only_when_a_probe_checks_it(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let east = probe("east", true).await?;

    let mut tcp = monitor("DB", MonitorType::Tcp).await?;
    tcp.probes().attach(&east).await?;
    let mut heartbeat = monitor("Cron", MonitorType::Heartbeat).await?;

    assert_eq!(dispatch_monitor_check(&mut tcp, true).await?, 1);
    assert_eq!(dispatch_monitor_check(&mut heartbeat, true).await?, 0);
    assert_eq!(dispatch_monitor_check(&mut heartbeat, false).await?, 1);

    pause_monitor(&mut tcp).await?;
    assert_eq!(dispatch_monitor_check(&mut tcp, false).await?, 0);

    queue.assert_pushed_times::<RunCheck>(2);

    Ok(())
}

#[derive(Clone)]
struct RefusingTcp;

#[async_trait]
impl TcpTransport for RefusingTcp {
    async fn connect(
        &self,
        _host: &str,
        _port: u16,
        _timeout: Duration,
        _family: IpFamily,
        _body: Option<&str>,
        _proxy_url: Option<&str>,
    ) -> SocketOutcome {
        SocketOutcome::failed(None, "Connection refused", None)
    }
}

#[laravel::test]
async fn run_check_records_a_result_for_the_probe(app: Application) -> laravel::Result<()> {
    app.swap(CheckMonitor::new(CheckTransports {
        tcp: std::sync::Arc::new(RefusingTcp),
        ..CheckTransports::default()
    }));
    let east = probe("east", true).await?;
    let off = probe("off", false).await?;
    let monitor = monitor("DB", MonitorType::Tcp).await?;

    app.job(RunCheck {
        monitor_id: monitor.id,
        probe_id: Some(east.id),
    })
    .await
    .assert_succeeded();

    let results = CheckResult::query().get().await?;
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].probe_id, Some(east.id));
    assert!(!results[0].success);
    assert_eq!(Monitor::find(monitor.id).await?.unwrap().status, MonitorStatus::Down);

    app.job(RunCheck {
        monitor_id: monitor.id,
        probe_id: Some(off.id),
    })
    .await
    .assert_succeeded();

    let mut deleted = monitor;
    deleted.soft_delete().await?;
    app.job(RunCheck {
        monitor_id: deleted.id,
        probe_id: Some(east.id),
    })
    .await
    .assert_succeeded();

    assert_eq!(CheckResult::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn pausing_and_resuming_broadcast_the_change(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let broadcasts = broadcast::fake();
    let mut monitor = monitor("DB", MonitorType::Tcp).await?;

    pause_monitor(&mut monitor).await?;
    pause_monitor(&mut monitor).await?;
    assert_eq!(monitor.status, MonitorStatus::Paused);
    broadcasts.assert_broadcasted_times::<MonitorStatusUpdated>(1);

    app.travel(5.minutes());
    resume_monitor(&mut monitor).await?;
    assert_eq!(monitor.status, MonitorStatus::Pending);
    assert_eq!(monitor.next_check_at, Some(now()));
    assert_eq!(monitor.last_status_changed_at, Some(now()));
    broadcasts.assert_broadcasted_where::<MonitorStatusUpdated>(|event| {
        event.payload["status"] == "pending" && event.payload["previous_status"] == "paused"
    });

    Ok(())
}

#[laravel::test]
async fn heartbeats_time_the_job_from_its_start_ping(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let mut monitor = monitor("Cron", MonitorType::Heartbeat).await?;

    assert!(
        receive_heartbeat(&mut monitor, HeartbeatSignal::Start, None)
            .await?
            .is_none()
    );
    assert_eq!(monitor.heartbeat_started_at, Some(now()));
    assert_eq!(monitor.next_check_at, Some(now() + SignedDuration::from_secs(60)));

    app.travel(3.seconds());
    let result = receive_heartbeat(&mut monitor, HeartbeatSignal::Finish, Some(99))
        .await?
        .unwrap();
    assert!(result.success);
    assert_eq!(result.latency_ms, Some(3000));
    assert_eq!(monitor.heartbeat_started_at, None);
    assert_eq!(monitor.last_heartbeat_at, Some(now()));
    assert_eq!(monitor.status, MonitorStatus::Up);

    let result = receive_heartbeat(&mut monitor, HeartbeatSignal::Error, Some(250))
        .await?
        .unwrap();
    assert!(!result.success);
    assert_eq!(result.latency_ms, Some(250));
    assert_eq!(result.message.as_deref(), Some("Heartbeat reported an error"));

    pause_monitor(&mut monitor).await?;
    assert!(
        receive_heartbeat(&mut monitor, HeartbeatSignal::Finish, None)
            .await?
            .is_none()
    );
    assert_eq!(CheckResult::query().count().await?, 2);

    Ok(())
}
