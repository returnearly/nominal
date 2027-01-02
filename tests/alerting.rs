use app::actions::{
    AlertPolicyInput, MaintenanceWindowInput, record_check_result, start_monitor_maintenance, sync_monitor_channels,
    update_alert_policy,
};
use app::checking::ProbeResult;
use app::enums::{AlertKind, MonitorType, NotificationChannelType};
use app::jobs::DeliverAlert;
use app::models::{Monitor, MonitorNotificationChannel, NotificationChannel};
use app::notifications::{ChannelMail, MonitorAlert, PagerDuty, Webhook, format_downtime};
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::model::{create, joined};
use laravel::notification;
use laravel::testing::prelude::*;
use serde_json::json;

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
        latency_ms: Some(42),
        http_status: Some(200),
        ..ProbeResult::default()
    }
}

async fn monitor() -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://api.example.com/health",
    })
    .await
}

async fn channel(channel_type: NotificationChannelType, config: &str) -> laravel::Result<NotificationChannel> {
    create!(NotificationChannel {
        name: "Ops",
        channel_type,
        config,
    })
    .await
}

async fn pivot(monitor: &Monitor) -> laravel::Result<MonitorNotificationChannel> {
    let mut channels = monitor.notification_channels().joined().get().await?;

    Ok(channels.remove(0).join)
}

fn kinds(notifications: &notification::NotificationFake) -> Vec<AlertKind> {
    notifications
        .sent::<MonitorAlert>()
        .iter()
        .map(|sent| sent.notification().kind)
        .collect()
}

#[laravel::test]
async fn alerts_once_the_failure_threshold_is_met(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let slack = channel(
        NotificationChannelType::Slack,
        r#"{"webhook_url":"https://hooks.slack.test/abc"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((&slack, joined!(MonitorNotificationChannel { failure_threshold: 2 })))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;
    notifications.assert_nothing_sent();

    record_check_result(&mut monitor, None, &failure()).await?;
    notifications.assert_sent_to_where::<MonitorAlert>(&slack, |sent| {
        sent.notification().kind == AlertKind::Down
            && sent.message::<Webhook>().is_some_and(|body| {
                body["text"] == "Nominal: monitor is down (API → https://api.example.com/health) — Connection refused"
            })
    });

    let state = pivot(&monitor).await?;
    assert!(state.triggered);
    assert_eq!(state.triggered_at, Some(laravel::now().timestamp()));
    assert_eq!(state.last_notified_at, Some(laravel::now().timestamp()));

    record_check_result(&mut monitor, None, &failure()).await?;
    assert_eq!(kinds(&notifications), [AlertKind::Down]);

    Ok(())
}

#[laravel::test]
async fn reminds_while_down_once_the_interval_passes(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let slack = channel(
        NotificationChannelType::Slack,
        r#"{"url":"https://hooks.slack.test/abc"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((
            &slack,
            joined!(MonitorNotificationChannel {
                failure_threshold: 1,
                reminder_interval_seconds: 300,
            }),
        ))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;
    record_check_result(&mut monitor, None, &failure()).await?;
    assert_eq!(kinds(&notifications), [AlertKind::Down]);

    app.travel(301.seconds());
    record_check_result(&mut monitor, None, &failure()).await?;
    assert_eq!(kinds(&notifications), [AlertKind::Down, AlertKind::Reminder]);
    notifications.assert_sent_where::<MonitorAlert>(|sent| {
        sent.notification().kind == AlertKind::Reminder
            && sent.message::<Webhook>().is_some_and(|body| {
                body["text"]
                    .as_str()
                    .unwrap()
                    .starts_with("Nominal: monitor is still down")
            })
    });

    Ok(())
}

#[laravel::test]
async fn recovers_after_the_success_threshold_and_minimum_open_time(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let discord = create!(NotificationChannel {
        name: "Discord",
        channel_type: NotificationChannelType::Discord,
        config: r#"{"webhook_url":"https://discord.test/hook"}"#,
        minimum_open_seconds: 600,
    })
    .await?;
    monitor
        .notification_channels()
        .attach((
            &discord,
            joined!(MonitorNotificationChannel {
                failure_threshold: 1,
                success_threshold: 2,
            }),
        ))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;
    record_check_result(&mut monitor, None, &success()).await?;
    record_check_result(&mut monitor, None, &success()).await?;
    assert_eq!(kinds(&notifications), [AlertKind::Down]);
    assert!(pivot(&monitor).await?.triggered);

    app.travel(601.seconds());
    record_check_result(&mut monitor, None, &success()).await?;
    assert_eq!(kinds(&notifications), [AlertKind::Down, AlertKind::Recovered]);
    notifications.assert_sent_where::<MonitorAlert>(|sent| {
        sent.notification().kind == AlertKind::Recovered
            && sent.message::<Webhook>().is_some_and(|body| {
                body["content"]
                    .as_str()
                    .unwrap()
                    .starts_with("Nominal: monitor recovered after 10m 1s (API")
            })
    });

    let state = pivot(&monitor).await?;
    assert!(!state.triggered);
    assert_eq!(state.triggered_at, None);

    Ok(())
}

#[laravel::test]
async fn resets_quietly_when_resolved_alerts_are_off(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let slack = channel(
        NotificationChannelType::Slack,
        r#"{"webhook_url":"https://hooks.slack.test/abc"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((
            &slack,
            joined!(MonitorNotificationChannel {
                failure_threshold: 1,
                success_threshold: 1,
                send_on_resolved: false,
            }),
        ))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;
    record_check_result(&mut monitor, None, &success()).await?;

    assert_eq!(kinds(&notifications), [AlertKind::Down]);
    assert!(!pivot(&monitor).await?.triggered);

    Ok(())
}

#[laravel::test]
async fn stays_quiet_during_maintenance(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let slack = channel(
        NotificationChannelType::Slack,
        r#"{"webhook_url":"https://hooks.slack.test/abc"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((&slack, joined!(MonitorNotificationChannel { failure_threshold: 1 })))
        .await?;

    start_monitor_maintenance(&monitor, MaintenanceWindowInput::default()).await?;
    record_check_result(&mut monitor, None, &failure()).await?;

    notifications.assert_nothing_sent();
    assert!(!pivot(&monitor).await?.triggered);

    Ok(())
}

#[laravel::test]
async fn builds_messages_for_each_channel_type(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let mut monitor = create!(Monitor {
        name: "Primary DB",
        description: "Check the replica lag runbook.",
        tags: laravel::db::Json(vec!["prod".to_string(), "db".to_string()]),
        monitor_type: MonitorType::Postgres,
        target: "postgres://app:secret@db.internal:5432/app",
    })
    .await?;
    let webhook = channel(
        NotificationChannelType::Webhook,
        r#"{"url":"https://hooks.example.test/in"}"#,
    )
    .await?;
    let pagerduty = channel(NotificationChannelType::Pagerduty, r#"{"integration_key":"R123"}"#).await?;
    let email = channel(NotificationChannelType::Mail, r#"{"to":"ops@example.com"}"#).await?;

    for channel in [&webhook, &pagerduty, &email] {
        monitor
            .notification_channels()
            .attach((channel, joined!(MonitorNotificationChannel { failure_threshold: 1 })))
            .await?;
    }

    record_check_result(&mut monitor, None, &failure()).await?;

    notifications.assert_sent_to_where::<MonitorAlert>(&webhook, |sent| {
        sent.message::<Webhook>().is_some_and(|body| {
            body["event"] == "down"
                && body["monitor"]["name"] == "Primary DB"
                && body["monitor"]["tags"] == json!(["prod", "db"])
                && body["monitor"]["type"] == "postgres"
                && body["monitor"]["target"].as_str().unwrap().contains("db.internal")
                && !body.to_string().contains("secret")
                && body["result"]["message"] == "Connection refused"
        })
    });

    notifications.assert_sent_to_where::<MonitorAlert>(&pagerduty, |sent| {
        sent.message::<PagerDuty>().is_some_and(|events| {
            let event = &events[0];

            event["event_action"] == "trigger"
                && event["dedup_key"] == monitor.id.to_string()
                && event["payload"]["severity"] == "error"
                && event["payload"]["summary"] == "Nominal: monitor is down: Primary DB — Connection refused"
                && !event["payload"]["source"].as_str().unwrap().contains("secret")
                && event["payload"]["group"] == "prod, db"
                && event["payload"]["custom_details"]["description"] == "Check the replica lag runbook."
                && event["links"][0]["text"] == "View in Nominal"
        })
    });

    notifications.assert_sent_to_where::<MonitorAlert>(&email, |sent| {
        sent.message::<ChannelMail>().is_some_and(|mail| {
            mail.subject == "Nominal: monitor is down"
                && mail.lines.contains(&"Monitor: Primary DB".to_string())
                && !mail.lines.iter().any(|line| line.contains("secret"))
                && mail.lines.contains(&"Tags: prod, db".to_string())
                && mail.lines.contains(&"Detail: Connection refused".to_string())
        })
    });

    Ok(())
}

#[laravel::test]
async fn delivers_webhooks_and_retries_pager_duty(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("events.pagerduty.com/*", client::sequence().push(503).push(202))
        .with("hooks.example.test/*", 200);
    let mut monitor = monitor().await?;
    let webhook = channel(
        NotificationChannelType::Webhook,
        r#"{"url":"https://hooks.example.test/in"}"#,
    )
    .await?;
    let pagerduty = channel(NotificationChannelType::Pagerduty, r#"{"routing_key":"R123"}"#).await?;

    for channel in [&webhook, &pagerduty] {
        monitor
            .notification_channels()
            .attach((channel, joined!(MonitorNotificationChannel { failure_threshold: 1 })))
            .await?;
    }

    record_check_result(&mut monitor, None, &failure()).await?;

    http.assert_sent(|request| {
        request.url() == "https://hooks.example.test/in" && request.data()["headline"] == "Nominal: monitor is down"
    });
    http.assert_sent(|request| {
        request.url() == "https://events.pagerduty.com/v2/enqueue"
            && request.data()["routing_key"] == "R123"
            && request.data()["event_action"] == "trigger"
    });
    http.assert_sent_count(3);

    let states = monitor.notification_channels().joined().get().await?;
    assert!(states.iter().all(|channel| channel.join.triggered));

    Ok(())
}

#[laravel::test]
async fn leaves_a_channel_untriggered_when_delivery_fails(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.test/*", 500);
    let mut monitor = monitor().await?;
    let webhook = channel(
        NotificationChannelType::Webhook,
        r#"{"url":"https://hooks.example.test/in"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((&webhook, joined!(MonitorNotificationChannel { failure_threshold: 1 })))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;
    assert!(!pivot(&monitor).await?.triggered);

    record_check_result(&mut monitor, None, &failure()).await?;
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn emails_through_the_default_mailer_without_smtp_settings(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut monitor = monitor().await?;
    let email = channel(
        NotificationChannelType::Mail,
        r#"{"to":"ops@example.com, oncall@example.com","from_address":"alerts@example.com","from_name":"Alerts"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((&email, joined!(MonitorNotificationChannel { failure_threshold: 1 })))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;

    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("ops@example.com")
            && sent.has_to("oncall@example.com")
            && sent.from().email() == "alerts@example.com"
            && sent.subject() == "Nominal: monitor is down"
            && sent
                .html()
                .is_some_and(|html| html.contains("Target: https://api.example.com/health"))
    });

    Ok(())
}

#[laravel::test]
async fn browser_channels_need_vapid_keys(_app: Application) -> laravel::Result<()> {
    let monitor = monitor().await?;
    let browser = channel(NotificationChannelType::Browser, "{}").await?;

    let error = notification::to(&browser)
        .send(MonitorAlert {
            monitor,
            result: failure(),
            kind: AlertKind::Down,
            downtime_seconds: None,
        })
        .await
        .unwrap_err();

    assert!(
        error.to_string().contains("Browser channel is missing VAPID keys."),
        "{error}"
    );

    Ok(())
}

#[laravel::test]
async fn recoveries_report_how_long_the_outage_lasted(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let webhook = channel(
        NotificationChannelType::Webhook,
        r#"{"url":"https://hooks.example.test/in"}"#,
    )
    .await?;
    let pagerduty = channel(NotificationChannelType::Pagerduty, r#"{"routing_key":"R123"}"#).await?;
    let email = channel(NotificationChannelType::Mail, r#"{"to":"ops@example.com"}"#).await?;

    for channel in [&webhook, &pagerduty, &email] {
        monitor
            .notification_channels()
            .attach((
                channel,
                joined!(MonitorNotificationChannel {
                    failure_threshold: 1,
                    success_threshold: 1,
                }),
            ))
            .await?;
    }

    record_check_result(&mut monitor, None, &failure()).await?;
    app.travel(125.minutes());
    record_check_result(&mut monitor, None, &success()).await?;

    notifications.assert_sent_to_where::<MonitorAlert>(&webhook, |sent| {
        sent.message::<Webhook>()
            .is_some_and(|body| body["event"] == "down" && body.get("downtime_seconds").is_none())
    });
    notifications.assert_sent_to_where::<MonitorAlert>(&webhook, |sent| {
        sent.message::<Webhook>().is_some_and(|body| {
            body["downtime_seconds"] == 7500 && body["headline"] == "Nominal: monitor recovered after 2h 5m"
        })
    });
    notifications.assert_sent_to_where::<MonitorAlert>(&pagerduty, |sent| {
        sent.message::<PagerDuty>()
            .is_some_and(|events| events[0]["payload"]["custom_details"]["downtime"] == "2h 5m")
    });
    notifications.assert_sent_to_where::<MonitorAlert>(&email, |sent| {
        sent.message::<ChannelMail>()
            .is_some_and(|mail| mail.lines.contains(&"Down for: 2h 5m".to_string()))
    });

    Ok(())
}

#[test]
fn formats_downtime() {
    for (seconds, label) in [
        (0, "0s"),
        (45, "45s"),
        (90, "1m 30s"),
        (7500, "2h 5m"),
        (90_061, "1d 1h 1m"),
    ] {
        assert_eq!(format_downtime(seconds), label);
    }
}

fn queued_app() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

#[laravel::test(app = queued_app)]
async fn alerts_are_queued_per_channel_and_retried(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let queue = laravel::queue::fake();
    let _http = client::fake().with("hooks.example.test/*", 500);
    let mut monitor = monitor().await?;
    let webhook = channel(
        NotificationChannelType::Webhook,
        r#"{"url":"https://hooks.example.test/in"}"#,
    )
    .await?;
    monitor
        .notification_channels()
        .attach((&webhook, joined!(MonitorNotificationChannel { failure_threshold: 1 })))
        .await?;

    record_check_result(&mut monitor, None, &failure()).await?;
    record_check_result(&mut monitor, None, &failure()).await?;

    queue.assert_pushed_times::<DeliverAlert>(1);
    queue.assert_pushed_where::<DeliverAlert>(|job| job.queue() == "alerts" && job.channel_id == webhook.id);

    let job = queue.pushed::<DeliverAlert>().remove(0).job().clone();

    app.job(job.clone()).await.assert_failed();
    assert!(pivot(&monitor).await?.triggered);

    app.job(job).attempt(4).await.assert_succeeded();
    assert!(!pivot(&monitor).await?.triggered);

    Ok(())
}

#[laravel::test]
async fn heartbeats_alert_and_recover_on_the_first_result(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let monitor = create!(Monitor {
        name: "Backup",
        monitor_type: MonitorType::Heartbeat,
        target: "/api/heartbeat/hidden-token",
        heartbeat_token: "hidden-token",
    })
    .await?;
    let slack = channel(
        NotificationChannelType::Slack,
        r#"{"webhook_url":"https://hooks.slack.test/abc"}"#,
    )
    .await?;
    sync_monitor_channels(&monitor, &[slack.id]).await?;

    app.post("/api/heartbeat/hidden-token/error").await.assert_ok();
    assert_eq!(kinds(&notifications), [AlertKind::Down]);
    notifications.assert_sent_where::<MonitorAlert>(|sent| {
        sent.message::<Webhook>()
            .is_some_and(|body| !body.to_string().contains("hidden-token"))
    });

    app.post("/api/heartbeat/hidden-token").await.assert_ok();
    assert_eq!(kinds(&notifications), [AlertKind::Down, AlertKind::Recovered]);

    Ok(())
}

#[laravel::test]
async fn alert_policies_change_without_resetting_state(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let mut monitor = monitor().await?;
    let slack = channel(
        NotificationChannelType::Slack,
        r#"{"webhook_url":"https://hooks.slack.test/abc"}"#,
    )
    .await?;

    assert!(
        update_alert_policy(&monitor, slack.id, AlertPolicyInput::default())
            .await
            .is_err()
    );
    sync_monitor_channels(&monitor, &[slack.id]).await?;
    assert_eq!(pivot(&monitor).await?.failure_threshold, 3);

    let policy = AlertPolicyInput {
        failure_threshold: Some(1),
        reminder_interval_seconds: Some(Some(600)),
        ..AlertPolicyInput::default()
    };
    update_alert_policy(&monitor, slack.id, policy).await?;
    record_check_result(&mut monitor, None, &failure()).await?;
    assert_eq!(kinds(&notifications), [AlertKind::Down]);

    let policy = AlertPolicyInput {
        send_on_resolved: Some(false),
        reminder_interval_seconds: Some(Some(0)),
        ..AlertPolicyInput::default()
    };
    update_alert_policy(&monitor, slack.id, policy).await?;
    sync_monitor_channels(&monitor, &[slack.id]).await?;

    let state = pivot(&monitor).await?;
    assert!(state.triggered);
    assert_eq!((state.failure_threshold, state.success_threshold), (1, 2));
    assert!(!state.send_on_resolved);
    assert_eq!(state.reminder_interval_seconds, None);

    let invalid = AlertPolicyInput {
        failure_threshold: Some(0),
        ..AlertPolicyInput::default()
    };
    assert!(update_alert_policy(&monitor, slack.id, invalid).await.is_err());

    Ok(())
}
