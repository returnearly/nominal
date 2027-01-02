use app::actions::create_api_token;
use app::enums::{MonitorType, NotificationChannelType};
use app::models::{Monitor, NotificationChannel, PersonalAccessToken, Probe, StatusPage, User};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;

async fn token() -> laravel::Result<String> {
    let user = User::factory().create().await?;

    create_api_token(&user, "terraform").await
}

async fn graphql(app: &Application, token: &str, query: &str, variables: serde_json::Value) -> serde_json::Value {
    app.post("/graphql")
        .token(token)
        .json(json!({ "query": query, "variables": variables }))
        .await
        .assert_ok()
        .json()
}

#[laravel::test]
async fn unauthenticated_requests_get_graphql_errors_with_a_200(app: Application) {
    let response = app
        .post("/graphql")
        .json(json!({ "query": "{ monitors { id } }" }))
        .await
        .assert_ok()
        .json();

    assert!(
        response["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Unauthenticated")
    );

    let response = app
        .post("/graphql")
        .token("1|not-a-real-token")
        .json(json!({ "query": "{ monitors { id } }" }))
        .await
        .assert_ok()
        .json();

    assert_eq!(response["errors"][0]["message"], "Unauthenticated.");
}

#[laravel::test]
async fn sanctum_tokens_authenticate_in_both_formats(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_api_token(&user, "terraform").await?;
    let (id, secret) = token.split_once('|').unwrap();

    assert_eq!(secret.len(), 48);
    assert_eq!(
        PersonalAccessToken::authenticate(&token)
            .await?
            .map(|user: User| user.id),
        Some(user.id)
    );
    assert_eq!(
        PersonalAccessToken::authenticate(secret).await?.map(|user| user.id),
        Some(user.id)
    );
    assert!(
        PersonalAccessToken::authenticate(&format!("{id}|wrong"))
            .await?
            .is_none()
    );
    assert!(PersonalAccessToken::authenticate("x|y").await?.is_none());

    let stored = PersonalAccessToken::find(id.parse::<i64>().unwrap()).await?.unwrap();
    assert!(stored.last_used_at.is_some());
    assert_eq!(stored.token, PersonalAccessToken::hash(secret));

    let mut expired = stored;
    update!(expired {
        expires_at: laravel::now().timestamp() - laravel::time::SignedDuration::from_secs(60)
    })
    .await?;
    assert!(PersonalAccessToken::authenticate(&token).await?.is_none());

    let response = app
        .post("/graphql")
        .token(&token)
        .json(json!({ "query": "{ probes { id } }" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(response["errors"][0]["message"], "Unauthenticated.");

    Ok(())
}

#[laravel::test]
async fn create_monitor_with_a_token(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let token = token().await?;
    let probe = create!(Probe {
        slug: "eu",
        name: "Europe",
        queue: "probe-eu",
        enabled: true,
        is_default: true,
    })
    .await?;

    let response = graphql(
        &app,
        &token,
        r#"
            mutation ($input: CreateMonitorInput!) {
                createMonitor(input: $input) {
                    id name type method status interval_seconds tags
                    requestHeaders { key value }
                    conditions { expression sort }
                    probes { slug }
                    uptime { oneHour twentyFourHours }
                    statusBadgeUrl
                }
            }
        "#,
        json!({
            "input": {
                "name": "API",
                "type": "GraphQL",
                "target": "https://api.example.com/graphql",
                "tags": ["prod", " Prod ", "api"],
                "requestHeaders": [{ "key": "X-Token", "value": "secret" }],
                "requestBody": "{ ping }",
                "intervalSeconds": 120,
            }
        }),
    )
    .await;

    assert!(response.get("errors").is_none(), "{response}");

    let created = &response["data"]["createMonitor"];
    assert_eq!(created["name"], "API");
    assert_eq!(created["type"], "GraphQL");
    assert_eq!(created["method"], "POST");
    assert_eq!(created["status"], "Pending");
    assert_eq!(created["interval_seconds"], 120);
    assert_eq!(created["tags"], json!(["prod", "api"]));
    assert_eq!(
        created["requestHeaders"],
        json!([{ "key": "X-Token", "value": "secret" }])
    );
    assert_eq!(
        created["conditions"],
        json!([{ "expression": "[STATUS] >= 200", "sort": 0 }, { "expression": "[STATUS] <= 299", "sort": 1 }])
    );
    assert_eq!(created["probes"], json!([{ "slug": probe.slug }]));
    assert_eq!(created["uptime"]["oneHour"], serde_json::Value::Null);

    let id = created["id"].as_str().unwrap();
    assert!(
        created["statusBadgeUrl"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/embed/badges/{id}/status.svg"))
    );

    let monitor = Monitor::find(id.parse::<laravel::str::Uuid>().unwrap()).await?.unwrap();
    assert_eq!(monitor.monitor_type, MonitorType::GraphQl);
    assert_eq!(monitor.request_body.as_deref(), Some("{ ping }"));

    let response = graphql(
        &app,
        &token,
        r#"
            mutation ($id: ID!) {
                updateMonitor(id: $id, input: { name: "Renamed", conditions: ["[STATUS] == 204"] }) {
                    name conditions { expression }
                }
            }
        "#,
        json!({ "id": id }),
    )
    .await;

    assert_eq!(response["data"]["updateMonitor"]["name"], "Renamed");
    assert_eq!(
        response["data"]["updateMonitor"]["conditions"],
        json!([{ "expression": "[STATUS] == 204" }])
    );

    let response = graphql(&app, &token, "{ monitors(tag: \"api\") { name } }", json!({})).await;
    assert_eq!(response["data"]["monitors"], json!([{ "name": "Renamed" }]));

    let response = graphql(
        &app,
        &token,
        "mutation ($id: ID!) { deleteMonitor(id: $id) }",
        json!({ "id": id }),
    )
    .await;
    assert_eq!(response["data"]["deleteMonitor"], true);

    let response = graphql(
        &app,
        &token,
        "query ($id: ID!) { monitor(id: $id) { id } }",
        json!({ "id": id }),
    )
    .await;
    assert_eq!(response["data"]["monitor"], serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn validation_errors_carry_laravels_message(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let token = token().await?;

    let response = graphql(
        &app,
        &token,
        r#"
            mutation {
                createMonitor(input: {
                    name: "Domain", type: Http, target: "https://example.com",
                    intervalSeconds: 60, conditions: ["[DOMAIN_EXPIRATION] > 720h"]
                }) { id }
            }
        "#,
        json!({}),
    )
    .await;

    assert!(
        response["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("[DOMAIN_EXPIRATION]"),
        "{response}"
    );
    assert_eq!(response["errors"][0]["extensions"]["category"], "validation");
    assert_eq!(response["data"], serde_json::Value::Null);

    let response = graphql(
        &app,
        &token,
        r#"
            mutation {
                createNotificationChannel(input: {
                    name: "Ops", type: Mail, slack: { webhookUrl: "https://hooks.slack.com/x" }
                }) { id }
            }
        "#,
        json!({}),
    )
    .await;

    let message = response["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("slack") && message.contains("Mail"), "{message}");

    Ok(())
}

#[laravel::test]
async fn notification_channels_round_trip_typed_config(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let token = token().await?;

    let response = graphql(
        &app,
        &token,
        r#"
            mutation {
                createNotificationChannel(input: {
                    name: "Ops mail", type: Mail, minimumOpenSeconds: 999999,
                    mail: { to: "ops@example.com", host: "smtp.example.com", port: 2525, fromName: "Nominal" }
                }) {
                    id type minimum_open_seconds
                    mail { to host port fromName fromAddress }
                    slack { webhookUrl }
                }
            }
        "#,
        json!({}),
    )
    .await;

    let channel = &response["data"]["createNotificationChannel"];
    assert_eq!(channel["type"], "Mail", "{response}");
    assert_eq!(channel["minimum_open_seconds"], 86_400);
    assert_eq!(
        channel["mail"],
        json!({ "to": "ops@example.com", "host": "smtp.example.com", "port": 2525, "fromName": "Nominal", "fromAddress": null })
    );
    assert_eq!(channel["slack"], serde_json::Value::Null);

    let stored = NotificationChannel::find(channel["id"].as_str().unwrap().parse::<laravel::str::Uuid>().unwrap())
        .await?
        .unwrap();
    assert_eq!(stored.channel_type, NotificationChannelType::Mail);
    assert_eq!(stored.setting("port").as_deref(), Some("2525"));

    let monitor = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await?;

    let response = graphql(
        &app,
        &token,
        "mutation ($monitor: ID!, $channels: [ID!]!) { syncMonitorChannels(monitorId: $monitor, channelIds: $channels) { notificationChannels { name } } }",
        json!({ "monitor": monitor.id.to_string(), "channels": [stored.id.to_string()] }),
    )
    .await;

    assert_eq!(
        response["data"]["syncMonitorChannels"]["notificationChannels"],
        json!([{ "name": "Ops mail" }])
    );

    let response = graphql(
        &app,
        &token,
        r#"mutation { createNotificationChannel(input: { name: "Browsers", type: Browser }) { type browser { deviceCount } } }"#,
        json!({}),
    )
    .await;

    assert_eq!(
        response["data"]["createNotificationChannel"],
        json!({ "type": "Browser", "browser": { "deviceCount": 0 } })
    );

    Ok(())
}

#[laravel::test]
async fn status_pages_and_incidents(app: Application) -> laravel::Result<()> {
    let token = token().await?;
    let monitor = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await?;

    let response = graphql(
        &app,
        &token,
        r#"
            mutation ($monitor: ID!) {
                createStatusPage(input: {
                    name: "Acme", slug: "acme", customDomain: "https://Status.Acme.test/",
                    password: "secret", monitors: [{ monitorId: $monitor, publicName: "Public API" }]
                }) {
                    id slug custom_domain theme published passwordProtected health publicUrl
                    listings { public_name sort monitor { name } }
                }
            }
        "#,
        json!({ "monitor": monitor.id.to_string() }),
    )
    .await;

    let page = &response["data"]["createStatusPage"];
    assert_eq!(page["custom_domain"], "status.acme.test", "{response}");
    assert_eq!(page["theme"], "Dark");
    assert_eq!(page["published"], false);
    assert_eq!(page["passwordProtected"], true);
    assert_eq!(page["health"], "Operational");
    assert_eq!(page["publicUrl"], "http://status.acme.test");
    assert_eq!(
        page["listings"],
        json!([{ "public_name": "Public API", "sort": 0, "monitor": { "name": "API" } }])
    );

    let page_id = page["id"].as_str().unwrap();
    let stored = StatusPage::find(page_id.parse::<laravel::str::Uuid>().unwrap())
        .await?
        .unwrap();
    assert!(stored.is_password_protected());

    let response = graphql(
        &app,
        &token,
        r#"
            mutation ($page: ID!) {
                createIncident(input: { statusPageId: $page, title: "Slow API", impact: Major, message: "Looking into it." }) {
                    id status impact resolved_at updates { status message }
                }
            }
        "#,
        json!({ "page": page_id }),
    )
    .await;

    let incident = &response["data"]["createIncident"];
    assert_eq!(incident["status"], "Investigating", "{response}");
    assert_eq!(incident["impact"], "Major");
    assert_eq!(
        incident["updates"],
        json!([{ "status": "Investigating", "message": "Looking into it." }])
    );

    let response = graphql(
        &app,
        &token,
        "query ($id: ID!) { statusPage(id: $id) { health } }",
        json!({ "id": page_id }),
    )
    .await;
    assert_eq!(response["data"]["statusPage"]["health"], "MajorOutage");

    let response = graphql(
        &app,
        &token,
        r#"
            mutation ($id: ID!) {
                addIncidentUpdate(incidentId: $id, input: { status: Resolved, message: " Fixed. " }) {
                    status resolved_at updates { message }
                }
            }
        "#,
        json!({ "id": incident["id"] }),
    )
    .await;

    let resolved = &response["data"]["addIncidentUpdate"];
    assert_eq!(resolved["status"], "Resolved", "{response}");
    assert!(resolved["resolved_at"].is_string());
    assert_eq!(resolved["updates"].as_array().unwrap().len(), 2);

    let response = graphql(&app, &token, "{ statusPages { password } }", json!({})).await;
    assert!(response["errors"][0]["message"].as_str().unwrap().contains("password"));

    Ok(())
}

#[laravel::test]
async fn maintenance_and_scheduled_reports(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let token = token().await?;
    let monitor = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await?;

    let response = graphql(
        &app,
        &token,
        r#"mutation ($id: ID!) { startMonitorMaintenance(monitorId: $id, title: "Deploy") { title phase monitors { name } } }"#,
        json!({ "id": monitor.id.to_string() }),
    )
    .await;

    assert_eq!(
        response["data"]["startMonitorMaintenance"],
        json!({ "title": "Deploy", "phase": "active", "monitors": [{ "name": "API" }] }),
        "{response}"
    );

    let response = graphql(
        &app,
        &token,
        "query ($id: ID!) { monitor(id: $id) { status activeMaintenanceWindow { title } } }",
        json!({ "id": monitor.id.to_string() }),
    )
    .await;
    assert_eq!(response["data"]["monitor"]["status"], "Maintenance");

    let response = graphql(
        &app,
        &token,
        "mutation ($id: ID!) { endMonitorMaintenance(monitorId: $id) { status activeMaintenanceWindow { title } } }",
        json!({ "id": monitor.id.to_string() }),
    )
    .await;
    assert_eq!(
        response["data"]["endMonitorMaintenance"],
        json!({ "status": "Pending", "activeMaintenanceWindow": null })
    );

    let response = graphql(
        &app,
        &token,
        r#"
            mutation {
                createScheduledReport(input: { name: " Weekly ", recipients: ["Ops@Example.com", "ops@example.com"], sendTime: "9:30" }) {
                    name type cadence scope send_time weekday recipients next_run_at
                }
            }
        "#,
        json!({}),
    )
    .await;

    let report = &response["data"]["createScheduledReport"];
    assert_eq!(report["name"], "Weekly", "{response}");
    assert_eq!(report["type"], "Uptime");
    assert_eq!(report["cadence"], "Weekly");
    assert_eq!(report["scope"], "All");
    assert_eq!(report["send_time"], "09:30");
    assert_eq!(report["weekday"], 1);
    assert_eq!(report["recipients"], json!(["ops@example.com"]));
    assert!(report["next_run_at"].as_str().unwrap().ends_with("09:30:00"));

    let response = graphql(
        &app,
        &token,
        r#"mutation { createScheduledReport(input: { name: "Tags", scope: Tags, recipients: ["ops@example.com"] }) { id } }"#,
        json!({}),
    )
    .await;
    assert_eq!(response["errors"][0]["message"], "Add at least one tag.");

    let response = graphql(
        &app,
        &token,
        "mutation ($id: ID!) { pauseMonitor(monitorId: $id) { status } }",
        json!({ "id": monitor.id.to_string() }),
    )
    .await;
    assert_eq!(response["data"]["pauseMonitor"]["status"], "Paused");

    let response = graphql(
        &app,
        &token,
        "mutation { updateMonitor(id: \"00000000-0000-0000-0000-000000000000\", input: {}) { id } }",
        json!({}),
    )
    .await;
    assert!(
        response["errors"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("No query results for model [App\\Models\\Monitor]")
    );

    Ok(())
}

#[laravel::test]
async fn clearing_statistics_resets_history_and_alerting(app: Application) -> laravel::Result<()> {
    use app::actions::{pause_monitor, record_check_result};
    use app::checking::ProbeResult;
    use app::enums::{AggregateGranularity, MonitorStatus};
    use app::models::{CheckAggregate, MonitorNotificationChannel};

    let _queue = queue::fake();
    let token = token().await?;
    let mut monitor = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await?;
    let channel = create!(NotificationChannel {
        name: "Ops",
        channel_type: NotificationChannelType::Webhook,
        config: r#"{"url":"https://example.com/hook"}"#,
    })
    .await?;
    monitor
        .notification_channels()
        .attach((
            &channel,
            laravel::model::joined!(MonitorNotificationChannel { failure_threshold: 1 }),
        ))
        .await?;
    record_check_result(&mut monitor, None, &ProbeResult::default()).await?;
    create!(CheckAggregate {
        monitor_id: monitor.id,
        period_start: laravel::now(),
        granularity: AggregateGranularity::Hour,
        down_count: 1,
    })
    .await?;
    assert!(monitor.notification_channels().joined().get().await?[0].join.triggered);

    let mutation = "mutation ($id: ID!) { clearMonitorStatistics(monitorId: $id) { status } }";
    let variables = json!({ "id": monitor.id.to_string() });
    let response = graphql(&app, &token, mutation, variables.clone()).await;
    assert_eq!(response["data"]["clearMonitorStatistics"]["status"], "Pending");

    let mut fresh = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(fresh.consecutive_failures, 0);
    assert!(fresh.last_checked_at.is_none());
    assert_eq!(fresh.check_results().count().await?, 0);
    assert_eq!(fresh.check_aggregates().count().await?, 0);

    let pivot = fresh.notification_channels().joined().get().await?.remove(0).join;
    assert!(!pivot.triggered && pivot.triggered_at.is_none() && pivot.last_notified_at.is_none());

    pause_monitor(&mut fresh).await?;
    graphql(&app, &token, mutation, variables).await;
    assert_eq!(Monitor::find_or_fail(monitor.id).await?.status, MonitorStatus::Paused);

    Ok(())
}

async fn seed_graph(app: &Application, token: &str, index: usize) -> laravel::Result<()> {
    let create = |query: String| async move {
        let response = graphql(app, token, &query, json!({})).await;
        assert!(response["errors"].is_null(), "{response}");
        response["data"]["created"]["id"].as_str().unwrap().to_string()
    };

    let monitor = create(format!(
        r#"mutation {{ created: createMonitor(input: {{ name: "M{index}", type: Http, target: "https://example.com" }}) {{ id }} }}"#
    ))
    .await;
    let channel = create(format!(
        r#"mutation {{ created: createNotificationChannel(input: {{ name: "C{index}", type: Browser }}) {{ id }} }}"#
    ))
    .await;
    create(format!(
        r#"mutation {{ created: syncMonitorChannels(monitorId: "{monitor}", channelIds: ["{channel}"]) {{ id }} }}"#
    ))
    .await;
    let page = create(format!(
        r#"mutation {{ created: createStatusPage(input: {{ name: "P{index}", slug: "p{index}", monitorIds: ["{monitor}"] }}) {{ id }} }}"#
    ))
    .await;
    create(format!(
        r#"mutation {{ created: createIncident(input: {{ statusPageId: "{page}", title: "I", message: "m", monitorIds: ["{monitor}"] }}) {{ id }} }}"#
    ))
    .await;
    create(format!(
        r#"mutation {{ created: createScheduledReport(input: {{ name: "R", recipients: ["a@example.com"], scope: Monitors, monitorIds: ["{monitor}"] }}) {{ id }} }}"#
    ))
    .await;
    create(format!(
        r#"mutation {{ created: startMonitorMaintenance(monitorId: "{monitor}", title: "W{index}") {{ id }} }}"#
    ))
    .await;

    let probe = Probe::query().first_or_fail().await?;
    create!(app::models::CheckResult {
        monitor_id: monitor.parse::<laravel::str::Uuid>().unwrap(),
        probe_id: probe.id,
        checked_at: laravel::now().timestamp(),
        success: true,
        latency_ms: 10,
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn relations_load_in_batches(app: Application) -> laravel::Result<()> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let _queue = queue::fake();
    let token = token().await?;
    create!(Probe {
        slug: "eu",
        name: "Europe",
        queue: "probe-eu",
        enabled: true,
        is_default: true,
    })
    .await?;

    let queries = Arc::new(AtomicUsize::new(0));
    let counter = queries.clone();
    laravel::db::listen(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let query = r#"{
        monitors {
            name status uptime { oneHour } conditions { expression } probes { slug }
            notificationChannels { browser { deviceCount } } checks { probe { slug } }
            aggregates { id } activeMaintenanceWindow { title }
        }
        maintenanceWindows { monitors { name } }
        scheduledReports { monitors { name } }
        statusPages {
            health listings { monitor { name } } monitors { name }
            incidents { statusPage { slug } updates { message } monitors { name } }
        }
    }"#;

    seed_graph(&app, &token, 0).await?;
    queries.store(0, Ordering::SeqCst);
    let one = graphql(&app, &token, query, json!({})).await;
    let for_one = queries.load(Ordering::SeqCst);
    assert!(one["errors"].is_null(), "{one}");

    for index in 1..5 {
        seed_graph(&app, &token, index).await?;
    }
    queries.store(0, Ordering::SeqCst);
    let many = graphql(&app, &token, query, json!({})).await;
    let for_many = queries.load(Ordering::SeqCst);
    assert!(many["errors"].is_null(), "{many}");
    assert!(for_one > 10);
    assert_eq!(for_one, for_many);

    let data = &many["data"];
    assert_eq!(data["monitors"].as_array().unwrap().len(), 5);
    for monitor in data["monitors"].as_array().unwrap() {
        let name = monitor["name"].as_str().unwrap();
        assert_eq!(monitor["status"], "Maintenance");
        assert_eq!(monitor["activeMaintenanceWindow"]["title"], name.replace('M', "W"));
        assert_eq!(monitor["uptime"]["oneHour"], 100.0);
        assert_eq!(monitor["conditions"].as_array().unwrap().len(), 2);
        assert_eq!(monitor["probes"][0]["slug"], "eu");
        assert_eq!(monitor["notificationChannels"][0]["browser"]["deviceCount"], 0);
        assert_eq!(monitor["checks"][0]["probe"]["slug"], "eu");
    }
    for page in data["statusPages"].as_array().unwrap() {
        let name = &page["monitors"][0]["name"];
        assert_eq!(&page["listings"][0]["monitor"]["name"], name);
        assert_eq!(&page["incidents"][0]["monitors"][0]["name"], name);
        assert_eq!(page["incidents"][0]["updates"][0]["message"], "m");
    }

    Ok(())
}

#[laravel::test]
async fn oversized_queries_and_batches_are_rejected(app: Application) -> laravel::Result<()> {
    let token = token().await?;

    let mut nested = String::from("id");
    for _ in 0..8 {
        nested = format!("activeMaintenanceWindow {{ monitors {{ {nested} }} }}");
    }
    let deep = graphql(&app, &token, &format!("{{ monitors {{ {nested} }} }}"), json!({})).await;
    assert_eq!(deep["errors"][0]["message"], "Query is nested too deep.");

    let fields: String = (0..app::graphql::MAX_COMPLEXITY)
        .map(|i| format!("f{i}: id "))
        .collect();
    let complex = graphql(&app, &token, &format!("{{ monitors {{ {fields} }} }}"), json!({})).await;
    assert_eq!(complex["errors"][0]["message"], "Query is too complex.");

    let mut of_type = String::from("name");
    for _ in 0..7 {
        of_type = format!("name ofType {{ {of_type} }}");
    }
    let introspection = format!("{{ __schema {{ types {{ fields {{ args {{ type {{ {of_type} }} }} }} }} }} }}");
    let introspected = graphql(&app, &token, &introspection, json!({})).await;
    assert!(introspected["errors"].is_null(), "{introspected}");

    let operation = json!({ "query": "{ probes { id } }" });
    let batch = app
        .post("/graphql")
        .token(&token)
        .json(vec![operation.clone(); 2])
        .await
        .assert_ok()
        .json();
    assert_eq!(batch.as_array().unwrap().len(), 2);
    app.post("/graphql")
        .token(&token)
        .json(vec![operation; app::graphql::MAX_BATCH + 1])
        .await
        .assert_status(400);

    Ok(())
}

#[laravel::test]
async fn long_timeouts_read_back_as_written(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let token = token().await?;

    let response = graphql(
        &app,
        &token,
        r#"mutation { createMonitor(input: { name: "Slow", type: Http, target: "https://example.com", timeoutSeconds: 300 }) { timeout_seconds } }"#,
        json!({}),
    )
    .await;

    assert_eq!(response["data"]["createMonitor"]["timeout_seconds"], 300, "{response}");

    Ok(())
}

#[laravel::test]
async fn alert_policies_and_check_options(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let token = token().await?;
    let create = "mutation ($input: CreateMonitorInput!) { createMonitor(input: $input) { id heartbeat_grace_seconds starttls request_body_encoding } }";

    let response = graphql(
        &app,
        &token,
        create,
        json!({ "input": { "name": "Job", "type": "Heartbeat", "target": "job", "heartbeatGraceSeconds": 300 } }),
    )
    .await;
    let job = response["data"]["createMonitor"].clone();
    assert_eq!(job["heartbeat_grace_seconds"], 300, "{response}");
    assert_eq!(job["starttls"], "Auto");

    let response = graphql(
        &app,
        &token,
        create,
        json!({ "input": { "name": "Mail", "type": "Tls", "target": "mail.test:2525", "starttls": "Smtp" } }),
    )
    .await;
    assert_eq!(response["data"]["createMonitor"]["starttls"], "Smtp", "{response}");

    let udp = |body: &str, condition: &str| {
        json!({ "input": {
            "name": "UDP", "type": "Udp", "target": "udp://host.test:9",
            "requestBody": body, "requestBodyEncoding": "Hex", "conditions": [condition],
        } })
    };
    let response = graphql(&app, &token, create, udp("00ff", "[CONNECTED] == true")).await;
    assert_eq!(
        response["data"]["createMonitor"]["request_body_encoding"], "Hex",
        "{response}"
    );
    for (body, condition) in [
        ("zz", "[CONNECTED] == true"),
        ("00", "[NOPE] == 1"),
        ("00", "[BODY]x == 1"),
    ] {
        let response = graphql(&app, &token, create, udp(body, condition)).await;
        assert_eq!(
            response["errors"][0]["extensions"]["category"], "validation",
            "{response}"
        );
    }

    let channel = create!(NotificationChannel {
        name: "Ops",
        channel_type: NotificationChannelType::Webhook,
        config: r#"{"url":"https://hooks.example.test/in"}"#,
    })
    .await?;
    let ids = json!({ "m": job["id"], "c": channel.id.to_string() });
    let response = graphql(
        &app,
        &token,
        "mutation ($m: ID!, $c: ID!) { syncMonitorChannels(monitorId: $m, channelIds: [$c]) { alertPolicies { channel { name } failure_threshold success_threshold send_on_resolved reminder_interval_seconds triggered } } }",
        ids.clone(),
    )
    .await;
    assert_eq!(
        response["data"]["syncMonitorChannels"]["alertPolicies"],
        json!([{ "channel": { "name": "Ops" }, "failure_threshold": 1, "success_threshold": 1, "send_on_resolved": true, "reminder_interval_seconds": null, "triggered": false }]),
        "{response}"
    );

    let update = "mutation ($m: ID!, $c: ID!, $input: UpdateAlertPolicyInput!) { updateAlertPolicy(monitorId: $m, channelId: $c, input: $input) { failure_threshold send_on_resolved reminder_interval_seconds } }";
    let with = |input: serde_json::Value| json!({ "m": ids["m"], "c": ids["c"], "input": input });
    let response = graphql(
        &app,
        &token,
        update,
        with(json!({ "failureThreshold": 4, "sendOnResolved": false, "reminderIntervalSeconds": 900 })),
    )
    .await;
    assert_eq!(
        response["data"]["updateAlertPolicy"],
        json!({ "failure_threshold": 4, "send_on_resolved": false, "reminder_interval_seconds": 900 }),
        "{response}"
    );
    let response = graphql(&app, &token, update, with(json!({ "reminderIntervalSeconds": null }))).await;
    assert_eq!(
        response["data"]["updateAlertPolicy"],
        json!({ "failure_threshold": 4, "send_on_resolved": false, "reminder_interval_seconds": null }),
        "{response}"
    );
    let response = graphql(&app, &token, update, with(json!({ "successThreshold": 0 }))).await;
    assert_eq!(
        response["errors"][0]["extensions"]["category"], "validation",
        "{response}"
    );

    let response = graphql(
        &app,
        &token,
        r#"mutation { createStatusPage(input: { name: "S", slug: "s", showTags: true, showCheckDetails: true }) { show_tags show_check_details show_maintenance_details } }"#,
        json!({}),
    )
    .await;
    assert_eq!(
        response["data"]["createStatusPage"],
        json!({ "show_tags": true, "show_check_details": true, "show_maintenance_details": false }),
        "{response}"
    );

    Ok(())
}
