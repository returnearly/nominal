//! These tests use a real database with real commits, so transactions overlap as they do in a worker.

use app::actions::{dispatch_due_checks, pause_monitor, record_check_result};
use app::checking::ProbeResult;
use app::enums::{MonitorStatus, MonitorType, NotificationChannelType};
use app::models::{CheckResult, Monitor, MonitorNotificationChannel, NotificationChannel, Probe};
use laravel::db::{self, col};
use laravel::model::{create, joined};
use laravel::testing::MakesConsoleRequests;

fn failure() -> ProbeResult {
    ProbeResult {
        message: Some("Connection refused".into()),
        ..ProbeResult::default()
    }
}

async fn monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name,
        monitor_type: MonitorType::Tcp,
        target: "127.0.0.1:1",
        next_check_at: laravel::now(),
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn overlapping_checks_keep_counters_and_alert_once() -> laravel::Result<()> {
    let url = app::testing::scratch_database("nominal_concurrency").await;
    let app = app::testing::unrefreshed()
        .with_envs([
            ("DATABASE_URL", url.as_str()),
            ("QUEUE_CONNECTION", "database"),
            ("CACHE_STORE", "database"),
        ])
        .create();
    app.command("migrate --force").await.assert_successful();

    app.scope(async || {
        let shared = monitor("Shared").await?;
        let channel = create!(NotificationChannel {
            name: "Ops",
            channel_type: NotificationChannelType::Webhook,
            config: r#"{"url":"http://127.0.0.1:1/hook"}"#,
        })
        .await?;
        shared
            .notification_channels()
            .attach((&channel, joined!(MonitorNotificationChannel { failure_threshold: 3 })))
            .await?;

        let result = failure();
        let recordings = (0..20).map(|_| {
            let mut stale = shared.clone();
            let result = &result;
            async move { record_check_result(&mut stale, None, result).await }
        });
        futures::future::try_join_all(recordings).await?;

        let fresh = Monitor::find_or_fail(shared.id).await?;
        assert_eq!(fresh.consecutive_failures, 20);
        assert_eq!(CheckResult::query().count().await?, 20);
        assert_eq!(db::table("jobs").filter(col("queue").eq("alerts")).count().await?, 1);

        let mut stale = fresh.clone();
        let mut paused = fresh;
        pause_monitor(&mut paused).await?;
        assert!(record_check_result(&mut stale, None, &result).await?.is_none());
        assert_eq!(stale.status, MonitorStatus::Paused);

        db::table("jobs").delete().await?;
        let probe = create!(Probe {
            slug: "local",
            name: "Local",
            queue: "checks.local",
        })
        .await?;
        for index in 0..30 {
            monitor(&format!("Monitor {index}"))
                .await?
                .probes()
                .attach(&probe)
                .await?;
        }

        assert_eq!(dispatch_due_checks().await?, 30);
        laravel::model::update!(Monitor::query() {
            next_check_at: laravel::now()
        })
        .await?;
        assert_eq!(dispatch_due_checks().await?, 0, "queued checks aren't queued twice");

        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.command("queue:work --queue=checks.local --concurrency=10 --stop-when-empty")
        .await
        .assert_successful();

    app.scope(async || {
        assert_eq!(CheckResult::query().count().await?, 50);
        assert_eq!(db::table("failed_jobs").count().await?, 0);

        Ok::<_, laravel::Error>(())
    })
    .await?;

    app::testing::drop_scratch_database(&url).await;

    Ok(())
}
