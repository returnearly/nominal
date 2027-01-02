//! Upgrades a database written by the PHP app. The fixtures, key, and tokens are throwaway test
//! data produced by running that app's migrations and actions.

use app::enums::{HttpMethod, MonitorStatus, MonitorType};
use app::jobs::RunCheck;
use app::models::*;
use laravel::testing::MakesConsoleRequests;
use laravel::testing::prelude::*;
use laravel::{cache, db, hash};

const APP_KEY: &str = "base64:/QLR5w31iJb0X0nv/WktbdAquKWDINEVTcLDYioN89g=";

#[tokio::test(flavor = "multi_thread")]
async fn databases_from_the_php_app_upgrade_in_place() -> laravel::Result<()> {
    let url = app::testing::scratch_database("nominal_upgrade").await;
    let (fixture, token) = if url.starts_with("postgres") {
        (
            include_str!("fixtures/php-postgres.sql"),
            "1|wzi1T5Y58SIQVkxdEHgDdfztrJklfmHzCqvl31lm07b6e2e8",
        )
    } else if url.starts_with("mysql") {
        (
            include_str!("fixtures/php-mysql.sql"),
            "1|Axf7vAQbVnhEyMsYCygXXwb6BgrkOHisHp5cLryib9be568a",
        )
    } else {
        (
            include_str!("fixtures/php-sqlite.sql"),
            "1|K3hzCbXYwr4ZTwqBcD5CHSEKzSazTptN3NWYKVu5d1128ccd",
        )
    };

    let app = app::testing::unrefreshed()
        .with_envs([
            ("DATABASE_URL", url.as_str()),
            ("APP_KEY", APP_KEY),
            ("INTERFACE_AUTH", "login"),
            ("CACHE_STORE", "database"),
            ("SESSION_DRIVER", "database"),
            ("QUEUE_CONNECTION", "database"),
        ])
        .create();

    app.scope(async || {
        db::default_connection()?.query(fixture).unprepared().await?;
        db::default_connection()?
            .query(
                "INSERT INTO monitor_notification_channel (monitor_id, notification_channel_id)
                 SELECT monitors.id, notification_channels.id FROM monitors, notification_channels
                 WHERE monitors.name = 'Legacy Heartbeat' AND notification_channels.name = 'Legacy Hook';
                 UPDATE monitors SET heartbeat_slug = 'gone', heartbeat_slug_enabled = TRUE
                 WHERE name = 'Legacy Deleted';",
            )
            .unprepared()
            .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.command("nominal:ready").await.assert_failed();
    app.command("migrate --force").await.assert_successful();
    app.command("nominal:ready").await.assert_successful();

    let response = app
        .post("/admin/login")
        .form([("email", "legacy@example.com"), ("password", "legacy-password")])
        .await;
    response.assert_redirect().assert_authenticated();
    app.get("/admin/monitors")
        .with_cookies_from(&response)
        .await
        .assert_ok();

    let graphql = app
        .post("/graphql")
        .token(token)
        .json(json!({ "query": "{ monitors { name status conditions { expression } probes { slug } } }" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(
        graphql["data"]["monitors"].as_array().map(Vec::len),
        Some(5),
        "{graphql}"
    );

    app.scope(async || {
        let named = async |name: &str| Monitor::query().filter(Monitor::name.eq(name)).first_or_fail().await;

        let http = named("Legacy HTTP").await?;
        assert_eq!(http.description.as_deref(), Some("From PHP"));
        assert_eq!(http.tag_list(), ["legacy"]);
        assert_eq!(http.headers().get("X-Legacy").map(String::as_str), Some("yes"));
        assert_eq!(
            http.outbound_proxy_url(),
            Some("http://user:pass@proxy.example.com:3128")
        );

        let graphql = named("Legacy GraphQL").await?;
        assert_eq!(graphql.monitor_type, MonitorType::GraphQl);
        assert_eq!(graphql.method, Some(HttpMethod::Post));
        assert!(graphql.headers().is_empty());

        let heartbeat = Monitor::find_heartbeat("legacy-backup").await?.unwrap();
        let link = heartbeat.notification_channels().joined().get().await?.remove(0).join;
        assert_eq!((link.failure_threshold, link.success_threshold), (1, 1));
        assert_eq!(heartbeat.heartbeat_grace_seconds, 0);
        assert_eq!(http.starttls, app::enums::StartTls::Auto);
        assert_eq!(http.request_body_encoding, app::enums::BodyEncoding::Text);

        let deleted = named("Legacy Deleted").await?;
        assert!(deleted.is_trashed());
        assert_eq!(deleted.heartbeat_slug, None);
        assert_eq!(Monitor::query().count().await?, 6);

        let tcp = named("Legacy TCP").await?;
        assert_eq!(tcp.status, MonitorStatus::Down);
        assert_eq!(tcp.consecutive_failures, 1);

        let results = CheckResult::query().get().await?;
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|result| result.condition_result_list().len() == 1));
        assert!(CheckAggregate::query().count().await? > 0);

        let hook = NotificationChannel::query()
            .filter(NotificationChannel::name.eq("Legacy Hook"))
            .first_or_fail()
            .await?;
        assert_eq!(
            hook.setting("url").as_deref(),
            Some("https://example.com/hooks/nominal")
        );
        assert_eq!(hook.monitors().get().await?.len(), 2);
        assert_eq!(PushSubscription::query().get().await?.len(), 1);

        let page = StatusPage::query().first_or_fail().await?;
        assert!(hash::check("legacy-secret", page.password.as_ref().unwrap()).await);
        assert_eq!(page.listings().get().await?.len(), 1);

        let incident = Incident::query().first_or_fail().await?;
        assert_eq!(incident.updates().get().await?.len(), 1);
        assert_eq!(incident.monitors().get().await?.len(), 1);
        assert_eq!(
            MaintenanceWindow::query()
                .first_or_fail()
                .await?
                .monitors()
                .get()
                .await?
                .len(),
            1
        );
        assert_eq!(
            ScheduledReport::query()
                .first_or_fail()
                .await?
                .monitors()
                .get()
                .await?
                .len(),
            1
        );

        cache::put("upgraded", "yes", 1.minutes()).await?;
        assert_eq!(cache::get::<String>("upgraded").await?.as_deref(), Some("yes"));
        let lock = cache::lock("upgraded", 10.seconds())?;
        assert!(lock.acquire().await?);
        lock.release().await?;

        assert_eq!(db::table("failed_jobs").count().await?, 0);
        assert_eq!(db::table("job_batches").count().await?, 0);
        RunCheck {
            monitor_id: http.id,
            probe_id: None,
        }
        .dispatch()
        .await?;
        assert_eq!(db::table("jobs").count().await?, 1);

        Ok::<_, laravel::Error>(())
    })
    .await?;

    app::testing::drop_scratch_database(&url).await;

    Ok(())
}
