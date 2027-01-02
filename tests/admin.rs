use app::actions::record_check_result;
use app::checking::ProbeResult;
use app::enums::{HttpMethod, IncidentStatus, MonitorStatus, MonitorType};
use app::jobs::RunCheck;
use app::mail::ScheduledReportMail;
use app::models::{
    CheckResult, Incident, IncidentUpdate, MaintenanceWindow, Monitor, MonitorCondition, NotificationChannel,
    PersonalAccessToken, Probe, PushSubscription, ScheduledReport, StatusPage, StatusPageMonitor, User,
};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, queue};
use serde_json::{Value, json};

fn managed_app() -> Application {
    app::testing::configure()
        .with_env("NOMINAL_API_MANAGED", "true")
        .create()
}

fn login_app() -> Application {
    app::testing::configure().with_env("INTERFACE_AUTH", "login").create()
}

fn reverb_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "nominal"),
            ("REVERB_APP_KEY", "public-key"),
            ("REVERB_APP_SECRET", "secret"),
            ("REVERB_HOST", "reverb"),
            ("REVERB_CLIENT_HOST", "ws.example.com"),
            ("REVERB_CLIENT_SCHEME", "https"),
        ])
        .create()
}

async fn monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name,
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await
}

async fn probe() -> laravel::Result<Probe> {
    create!(Probe {
        slug: "east",
        name: "East",
        queue: "checks",
        is_default: true,
    })
    .await
}

fn page_form(slug: &str) -> Value {
    json!({
        "name": "Acme", "slug": slug, "theme": "dark", "refresh_seconds": "30",
        "published": true, "headline": "Hello", "listings": [],
    })
}

async fn status_page(app: &Application, slug: &str, monitors: &[&Monitor]) -> laravel::Result<StatusPage> {
    let mut form = page_form(slug);
    form["listings"] = monitors
        .iter()
        .map(|monitor| json!({ "monitor_id": monitor.id, "public_name": "" }))
        .collect();
    app.post("/admin/status-pages").json(form).await.assert_redirect();

    StatusPage::first_where(StatusPage::slug.eq(slug))
        .await
        .map(Option::unwrap)
}

async fn channel(app: &Application, kind: &str, config: Value) -> laravel::Result<NotificationChannel> {
    app.post("/admin/settings/channels")
        .json(json!({ "name": "Ops", "type": kind, "minimum_open_seconds": "0", "config": config }))
        .await
        .assert_redirect();

    NotificationChannel::query().first_or_fail().await
}

#[laravel::test]
async fn every_admin_page_renders_when_empty(app: Application) {
    app.get("/").await.assert_redirect_to("/admin");
    app.get("/admin").await.assert_redirect_to("/admin/monitors");

    for (path, component) in [
        ("monitors", "Monitors/Index"),
        ("monitors/create", "Monitors/Form"),
        ("history", "History/Index"),
        ("status-pages", "StatusPages/Index"),
        ("status-pages/create", "StatusPages/Form"),
        ("incidents", "Incidents/Index"),
        ("incidents/create", "Incidents/Form"),
        ("maintenance", "Maintenance/Index"),
        ("maintenance/create", "Maintenance/Form"),
        ("scheduled-reports", "ScheduledReports/Index"),
        ("scheduled-reports/create", "ScheduledReports/Form"),
        ("settings", "Settings/Index"),
        ("settings/channels", "Channels/Index"),
        ("settings/channels/create", "Channels/Form"),
        ("settings/probes", "Probes/Index"),
        ("settings/probes/create", "Probes/Form"),
        ("settings/users", "Users/Index"),
        ("settings/users/create", "Users/Form"),
    ] {
        app.get(format!("/admin/{path}"))
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }
}

#[laravel::test]
async fn monitors_can_be_created_edited_and_deleted(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let probe = probe().await?;
    let channel = channel(&app, "webhook", json!({ "url": "https://hooks.example.test/in" })).await?;
    let mut form = json!({
        "name": "API", "type": "graphql", "target": "https://example.com/graphql", "method": "",
        "description": "", "tags": ["api", "prod"], "request_body": "{ ping }", "conditions": [],
        "interval_seconds": "60", "timeout_seconds": 10, "ip_family": "any", "enabled": true,
        "request_headers": [{ "name": "X-Key", "value": "1" }],
        "probe_ids": [probe.id], "channel_ids": [channel.id],
    });

    app.post("/admin/monitors")
        .json(&form)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Monitors/Show")
        .flash("toast.message", "Monitor created.")
        .equals("monitor.probes", json!(["East"]))
        .equals("monitor.channels", json!(["Ops"]));
    queue.assert_pushed::<RunCheck>();

    let monitor = Monitor::query().first_or_fail().await?;
    let base = format!("/admin/monitors/{}", monitor.id);
    assert_eq!(monitor.method, Some(HttpMethod::Post));
    assert_eq!(monitor.request_body.as_deref(), Some("{ ping }"));
    assert_eq!(monitor.tag_list(), ["api", "prod"]);
    assert_eq!(monitor.headers()["X-Key"], "1");
    assert_eq!(monitor.conditions().count().await?, 2);

    app.get(format!("/admin/monitors/create?replicate={}", monitor.id))
        .await
        .assert_inertia()
        .equals("monitor.id", Value::Null)
        .equals("monitor.name", "API (copy)")
        .equals("monitor.channel_ids", json!([channel.id]));

    form["request_body"] = json!("");
    form["tags"] = json!([]);
    form["channel_ids"] = json!([]);
    form["conditions"] = json!(["[STATUS] < 300"]);
    app.put(&base).json(&form).await.assert_redirect_to(&base);

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.request_body, None);
    assert!(monitor.tag_list().is_empty());
    assert_eq!(
        monitor.conditions().pluck(MonitorCondition::expression).await?,
        ["[STATUS] < 300"]
    );
    assert_eq!(monitor.notification_channels().query().count().await?, 0);

    app.get(format!("{base}/edit"))
        .await
        .assert_inertia()
        .equals("monitor.conditions", json!(["[STATUS] < 300"]));

    app.delete(&base).await.assert_redirect_to("/admin/monitors");
    assert!(Monitor::find_or_fail(monitor.id).await?.is_trashed());
    app.get(&base).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn invalid_monitors_report_form_fields(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();

    app.post("/admin/monitors")
        .json(json!({ "name": "Site", "type": "dns", "target": "", "conditions": ["nonsense"] }))
        .await
        .assert_invalid(&["target", "dns_query_name", "conditions.0"]);

    app.post("/admin/monitors")
        .json(json!({
            "name": "Site", "type": "http", "target": "https://example.com",
            "conditions": ["[DOMAIN_EXPIRATION] > 720h"],
        }))
        .await
        .assert_invalid(&["interval_seconds"]);

    let mut slow = json!({ "name": "Slow", "type": "http", "target": "https://example.com", "timeout_seconds": 300 });
    app.post("/admin/monitors")
        .json(&slow)
        .await
        .assert_invalid(&["timeout_seconds"]);

    let legacy = create!(Monitor {
        name: "Slow",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
        timeout_seconds: 300,
    })
    .await?;
    let path = format!("/admin/monitors/{}", legacy.id);
    app.put(&path).json(&slow).await.assert_redirect_to(&path);
    slow["timeout_seconds"] = json!(301);
    app.put(&path).json(&slow).await.assert_invalid(&["timeout_seconds"]);
    legacy.delete().await?;

    app.post("/admin/monitors")
        .json(json!({ "name": "Backup", "type": "heartbeat", "target": "" }))
        .await
        .assert_redirect();

    let monitor = Monitor::query().first_or_fail().await?;
    assert!(monitor.target.starts_with("/api/heartbeat/"));
    app.get(format!("/admin/monitors/{}", monitor.id))
        .await
        .assert_inertia()
        .has_count("monitor.heartbeat_urls", 4);

    Ok(())
}

#[laravel::test]
async fn the_monitor_list_filters_and_counts(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    app.post("/admin/monitors")
        .json(json!({ "name": "Alpha", "type": "http", "target": "https://a.test", "tags": ["prod"] }))
        .await
        .assert_redirect();
    let beta = monitor("Beta").await?;
    app.post(format!("/admin/monitors/{}/maintenance", beta.id))
        .json(json!({ "title": "Upgrade", "ends_at": null }))
        .await
        .assert_redirect();

    app.get("/admin/monitors")
        .await
        .assert_inertia()
        .has_count("monitors.data", 2)
        .equals("stats.pending", 1)
        .equals("stats.maintenance", 1)
        .equals("tags", json!(["prod"]));

    for (query, name) in [
        ("status=maintenance", "Beta"),
        ("status=pending", "Alpha"),
        ("tag=prod", "Alpha"),
        ("q=pro", "Alpha"),
        ("q=Beta&type=http", "Beta"),
    ] {
        app.get(format!("/admin/monitors?{query}"))
            .await
            .assert_inertia()
            .has_count("monitors.data", 1)
            .equals("monitors.data.0.name", name);
    }

    app.get("/admin/monitors?status=bogus")
        .await
        .assert_inertia()
        .has_count("monitors.data", 2);

    Ok(())
}

#[laravel::test]
async fn monitor_actions_work(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let mut monitor = monitor("API").await?;
    monitor.probes().attach(&probe().await?).await?;
    let base = format!("/admin/monitors/{}", monitor.id);

    app.post(format!("{base}/check"))
        .from(&base)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast.kind", "success");
    queue.assert_pushed::<RunCheck>();

    app.post(format!("{base}/pause")).await.assert_redirect();
    assert_eq!(Monitor::find_or_fail(monitor.id).await?.status, MonitorStatus::Paused);
    app.post(format!("{base}/resume")).await.assert_redirect();
    assert_ne!(Monitor::find_or_fail(monitor.id).await?.status, MonitorStatus::Paused);

    app.post(format!("{base}/maintenance"))
        .json(json!({ "title": "Upgrade" }))
        .await
        .assert_redirect();
    app.get(&base)
        .await
        .assert_inertia()
        .equals("monitor.status", "maintenance")
        .equals("monitor.direct_maintenance", true);
    app.delete(format!("{base}/maintenance")).await.assert_redirect();
    app.get(&base)
        .await
        .assert_inertia()
        .equals("monitor.maintenance", Value::Null);

    for success in [true, false] {
        let result = ProbeResult {
            success,
            connected: success,
            latency_ms: Some(40),
            ..ProbeResult::default()
        };
        record_check_result(&mut monitor, None, &result).await?;
    }

    app.get(&base).await.assert_inertia().has_count("history.data", 2);
    app.get(format!("/admin/history?success=0&monitor_id={}", monitor.id))
        .await
        .assert_inertia()
        .has_count("results.data", 1)
        .equals("results.data.0.monitor_name", "API");

    app.post(format!("{base}/clear-statistics")).await.assert_redirect();
    assert_eq!(CheckResult::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = managed_app)]
async fn api_managed_installs_lock_monitors_and_channels(app: Application) -> laravel::Result<()> {
    let monitor = monitor("API").await?;
    let base = format!("/admin/monitors/{}", monitor.id);
    let form = json!({ "name": "X", "type": "http", "target": "https://x.test" });

    app.get("/admin/monitors/create").await.assert_forbidden();
    app.get("/admin/settings/channels/create").await.assert_forbidden();
    app.get(format!("{base}/edit"))
        .await
        .assert_inertia()
        .equals("readOnly", true);
    app.post("/admin/monitors").json(&form).await.assert_forbidden();
    app.put(&base).json(&form).await.assert_forbidden();
    app.delete(&base).await.assert_forbidden();
    app.post("/admin/settings/channels")
        .json(json!({ "name": "X", "type": "web_push" }))
        .await
        .assert_forbidden();
    app.post(format!("{base}/pause")).await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn status_pages_can_be_managed(app: Application) -> laravel::Result<()> {
    let one = monitor("One").await?;
    let two = monitor("Two").await?;
    let page = status_page(&app, "acme", &[&one, &two]).await?;
    let base = format!("/admin/status-pages/{}", page.id);

    app.post("/admin/status-pages")
        .json(page_form("acme"))
        .await
        .assert_invalid(&["slug"]);

    let mut form = page_form("acme");
    form["headline"] = json!("");
    form["password_protected"] = json!(true);
    form["custom_domain"] = json!("nominal.test");
    app.put(&base)
        .json(&form)
        .await
        .assert_invalid(&["password", "custom_domain"]);

    form["custom_domain"] = json!("status.acme.test");
    form["password"] = json!("hunter22");
    form["listings"] = json!([
        { "monitor_id": two.id, "public_name": "Second" },
        { "monitor_id": one.id, "public_name": "" },
    ]);
    app.put(&base)
        .json(&form)
        .await
        .assert_redirect_to(format!("{base}/edit"));

    let page = StatusPage::find_or_fail(page.id).await?;
    assert_eq!(page.headline, None);
    assert!(page.is_password_protected());
    assert_eq!(
        page.listings()
            .order_by(StatusPageMonitor::sort.asc())
            .pluck(StatusPageMonitor::monitor_id)
            .await?,
        [two.id, one.id]
    );

    form["password"] = json!("");
    app.put(&base).json(&form).await.assert_redirect();
    assert!(StatusPage::find_or_fail(page.id).await?.is_password_protected());

    app.get("/admin/status-pages")
        .await
        .assert_inertia()
        .equals("pages.data.0.monitor_count", 2);
    app.get(format!("{base}/edit"))
        .await
        .assert_inertia()
        .equals("page.listings.0.public_name", "Second");

    app.delete(&base).await.assert_redirect_to("/admin/status-pages");
    assert_eq!(StatusPage::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn incidents_and_their_updates_can_be_managed(app: Application) -> laravel::Result<()> {
    let listed = monitor("Listed").await?;
    let other = monitor("Other").await?;
    let page = status_page(&app, "acme", &[&listed]).await?;
    let second = status_page(&app, "second", &[]).await?;
    let at = "2026-12-01T10:00:00.000Z";
    let mut form = json!({
        "status_page_id": page.id, "title": "Outage", "status": "investigating", "impact": "major",
        "started_at": at, "resolved_at": null, "monitor_ids": [listed.id, other.id],
        "updates": [
            { "id": null, "status": "investigating", "message": "Looking", "posted_at": at },
            { "id": null, "status": "identified", "message": "Found", "posted_at": "2026-12-01T10:05:00Z" },
        ],
    });

    app.post("/admin/incidents")
        .json(&form)
        .await
        .assert_redirect_to("/admin/incidents");
    let incident = Incident::query().first_or_fail().await?;
    let base = format!("/admin/incidents/{}", incident.id);
    assert_eq!(incident.monitors().query().pluck(Monitor::id).await?, [listed.id]);

    app.get("/admin/incidents?status=investigating")
        .await
        .assert_inertia()
        .equals("incidents.data.0.status_page_name", "Acme");
    app.get(format!("{base}/edit"))
        .await
        .assert_inertia()
        .has_count("incident.updates", 2);

    let first = incident
        .updates()
        .order_by(IncidentUpdate::posted_at.asc())
        .first_or_fail()
        .await?;
    form["status_page_id"] = json!(second.id);
    form["status"] = json!("resolved");
    form["updates"] = json!([
        { "id": first.id, "status": "investigating", "message": "Edited", "posted_at": at },
        { "id": null, "status": "resolved", "message": "Fixed", "posted_at": "2026-12-01T11:00:00Z" },
    ]);
    app.put(&base).json(&form).await.assert_redirect();

    let incident = Incident::find_or_fail(incident.id).await?;
    assert_eq!(incident.status, IncidentStatus::Resolved);
    assert_eq!(incident.status_page_id, second.id);
    assert!(incident.resolved_at.is_some());
    assert_eq!(
        incident
            .updates()
            .order_by(IncidentUpdate::posted_at.asc())
            .pluck(IncidentUpdate::message)
            .await?,
        ["Edited", "Fixed"]
    );

    app.delete(&base).await.assert_redirect();
    assert_eq!(Incident::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn maintenance_windows_can_be_managed(app: Application) -> laravel::Result<()> {
    let monitor = monitor("API").await?;
    let mut form = json!({
        "title": "Upgrade", "message": "", "starts_at": "2099-01-01T10:00:00Z",
        "ends_at": "2099-01-01T09:00:00Z", "applies_to_all": false, "monitor_ids": [monitor.id],
    });

    app.post("/admin/maintenance")
        .json(&form)
        .await
        .assert_invalid(&["ends_at"]);

    form["ends_at"] = Value::Null;
    app.post("/admin/maintenance").json(&form).await.assert_redirect();
    let window = MaintenanceWindow::query().first_or_fail().await?;
    let base = format!("/admin/maintenance/{}", window.id);

    app.get("/admin/maintenance")
        .await
        .assert_inertia()
        .equals("windows.data.0.phase", "scheduled")
        .equals("windows.data.0.monitor_count", 1);
    app.get(format!("{base}/edit")).await.assert_ok();

    form["applies_to_all"] = json!(true);
    app.put(&base).json(&form).await.assert_redirect();
    assert!(MaintenanceWindow::find_or_fail(window.id).await?.applies_to_all);

    app.post(format!("{base}/end")).await.assert_redirect();
    assert!(MaintenanceWindow::find_or_fail(window.id).await?.cancelled_at.is_some());
    app.get(format!("{base}/edit")).await.assert_forbidden();

    app.delete(&base).await.assert_redirect();
    assert_eq!(MaintenanceWindow::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn scheduled_reports_can_be_managed_and_sent(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut form = json!({
        "name": "Weekly", "enabled": true, "type": "uptime", "cadence": "weekly", "send_time": "09:30",
        "weekday": "3", "day_of_month": 1, "scope": "monitors", "recipients": ["ops@example.com"],
        "monitor_ids": [], "tags": [],
    });

    app.post("/admin/scheduled-reports")
        .json(&form)
        .await
        .assert_invalid(&["monitor_ids"]);

    form["scope"] = json!("all");
    app.post("/admin/scheduled-reports").json(&form).await.assert_redirect();
    let report = ScheduledReport::query().first_or_fail().await?;
    let base = format!("/admin/scheduled-reports/{}", report.id);
    assert_eq!(report.weekday, Some(3));

    app.get("/admin/scheduled-reports").await.assert_ok();
    app.get(format!("{base}/edit")).await.assert_ok();

    form["cadence"] = json!("daily");
    app.put(&base).json(&form).await.assert_redirect();
    let before = ScheduledReport::find_or_fail(report.id).await?.next_run_at;

    app.post(format!("{base}/send")).await.assert_redirect();
    mail.assert_sent_times::<ScheduledReportMail>(1);
    assert_eq!(ScheduledReport::find_or_fail(report.id).await?.next_run_at, before);

    app.delete(&base).await.assert_redirect();
    assert_eq!(ScheduledReport::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn channels_can_be_managed_and_tested(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.test/*", client::sequence().push(200).push(500));

    app.post("/admin/settings/channels")
        .json(json!({ "name": "Ops", "type": "mail", "config": { "to": "", "port": "99999" } }))
        .await
        .assert_invalid(&["config.to", "config.port"]);

    let channel = channel(&app, "webhook", json!({ "url": "https://hooks.example.test/in" })).await?;
    let base = format!("/admin/settings/channels/{}", channel.id);
    let edit = format!("{base}/edit");

    app.get("/admin/settings/channels")
        .await
        .assert_inertia()
        .equals("channels.data.0.destination", "hooks.example.test");
    app.get(&edit)
        .await
        .assert_inertia()
        .equals("channel.config.url", "https://hooks.example.test/in");

    for kind in ["success", "error"] {
        app.post(format!("{base}/test"))
            .from(&edit)
            .follow_redirects()
            .await
            .assert_inertia()
            .flash("toast.kind", kind);
    }
    http.assert_sent(|request| request.data()["event"] == "test");

    app.put(&base)
        .json(json!({ "name": "Mail", "type": "mail", "minimum_open_seconds": 60, "config": { "to": "a@b.test" } }))
        .await
        .assert_redirect();
    assert_eq!(
        NotificationChannel::find_or_fail(channel.id)
            .await?
            .minimum_open_seconds,
        60
    );

    app.delete(&base).await.assert_redirect();
    assert_eq!(NotificationChannel::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn browser_channels_manage_devices_and_keys(app: Application) -> laravel::Result<()> {
    let channel = channel(&app, "web_push", json!({ "vapid_public_key": "forged" })).await?;
    let key = channel.config_string(&["vapid_public_key"]).unwrap();
    assert_ne!(key, "forged");
    let base = format!("/admin/settings/channels/{}", channel.id);
    let device = json!({ "endpoint": "https://push.example.test/1", "public_key": "key", "auth_token": "auth" });

    app.post(format!("{base}/devices"))
        .header("User-Agent", "TestBrowser")
        .json(&device)
        .await
        .assert_redirect();
    let subscription = PushSubscription::query().first_or_fail().await?;
    assert_eq!(subscription.user_agent.as_deref(), Some("TestBrowser"));
    assert!(subscription.user_id.is_some());

    app.get(format!("{base}/edit"))
        .await
        .assert_inertia()
        .equals("channel.config", json!({}))
        .equals("push.public_key", key.as_str())
        .has_count("push.devices", 1);

    app.delete(format!("{base}/devices/{}", subscription.id))
        .await
        .assert_redirect();
    assert_eq!(PushSubscription::query().count().await?, 0);

    app.post(format!("{base}/devices"))
        .json(&device)
        .await
        .assert_redirect();
    app.post(format!("{base}/regenerate-keys")).await.assert_redirect();
    assert_eq!(PushSubscription::query().count().await?, 0);
    let channel = NotificationChannel::find_or_fail(channel.id).await?;
    assert_ne!(channel.config_string(&["vapid_public_key"]), Some(key));

    Ok(())
}

#[laravel::test]
async fn probes_can_be_managed(app: Application) -> laravel::Result<()> {
    let monitor = monitor("API").await?;
    let mut form = json!({
        "name": "West", "slug": "west", "queue": "checks.west", "enabled": true,
        "is_default": true, "apply_to_existing_monitors": true,
    });

    app.post("/admin/settings/probes").json(&form).await.assert_redirect();
    app.post("/admin/settings/probes")
        .json(&form)
        .await
        .assert_invalid(&["slug"]);

    let probe = Probe::query().first_or_fail().await?;
    let base = format!("/admin/settings/probes/{}", probe.id);
    assert_eq!(monitor.probes().query().count().await?, 1);
    app.get("/admin/settings/probes")
        .await
        .assert_inertia()
        .equals("probes.data.0.monitor_count", 1);
    app.get(format!("{base}/edit")).await.assert_ok();

    form["enabled"] = json!(false);
    app.put(&base).json(&form).await.assert_redirect();
    assert!(!Probe::find_or_fail(probe.id).await?.enabled);

    app.delete(&base).await.assert_redirect();
    assert_eq!(Probe::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = login_app)]
async fn users_can_be_managed(app: Application) -> laravel::Result<()> {
    let me = User::factory().create().await?;
    let mut form = json!({ "name": "Ada", "email": "Ada@Example.com", "password": "", "password_confirmation": "" });

    app.post("/admin/settings/users")
        .acting_as(&me)
        .json(&form)
        .await
        .assert_invalid(&["password"]);

    form["password"] = json!("correct-horse");
    form["password_confirmation"] = json!("correct-horse");
    app.post("/admin/settings/users")
        .acting_as(&me)
        .json(&form)
        .await
        .assert_redirect();
    let ada = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first_or_fail()
        .await?;
    let base = format!("/admin/settings/users/{}", ada.id);

    app.post("/admin/login")
        .form([("email", "ada@example.com"), ("password", "correct-horse")])
        .await
        .assert_authenticated_as(&ada);

    app.get(format!("{base}/edit"))
        .acting_as(&me)
        .await
        .assert_inertia()
        .missing("user.password");
    app.put(&base)
        .acting_as(&me)
        .json(json!({ "name": "Ada L", "email": ada.email, "password": "" }))
        .await
        .assert_redirect();
    assert_eq!(User::find_or_fail(ada.id).await?.name, "Ada L");

    app::actions::create_api_token(&ada, "ci").await?;
    app.delete(format!("/admin/settings/users/{}", me.id))
        .acting_as(&me)
        .await
        .assert_forbidden();
    app.delete(&base).acting_as(&me).await.assert_redirect();
    assert_eq!(User::query().count().await?, 1);
    assert_eq!(PersonalAccessToken::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn api_tokens_can_be_created_and_revoked(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.post("/admin/settings/tokens")
        .json(json!({ "name": "terraform", "user_id": owner.id.to_string() }))
        .follow_redirects()
        .await
        .assert_inertia()
        .has_flash("token")
        .equals("tokens.0.user", owner.email.as_str());

    let token = PersonalAccessToken::query().first_or_fail().await?;
    app.delete(format!("/admin/settings/tokens/{}", token.id))
        .await
        .assert_redirect();
    assert_eq!(PersonalAccessToken::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = reverb_app)]
async fn live_updates_use_the_public_reverb_address(app: Application) {
    app.get("/admin/monitors").await.assert_inertia().equals(
        "nominal.reverb",
        json!({ "key": "public-key", "host": "ws.example.com", "port": 443, "scheme": "https" }),
    );

    app.post("/broadcasting/auth")
        .form([("socket_id", "123.456"), ("channel_name", "private-monitors")])
        .await
        .assert_ok();
}

#[laravel::test]
async fn lists_can_be_searched_and_sorted(app: Application) -> laravel::Result<()> {
    for (name, day, latency_ms) in [("Alpha", "01", 300), ("Zulu", "02", 100)] {
        let slug = name.to_lowercase();
        let monitor = monitor(name).await?;
        create!(CheckResult {
            monitor: &monitor,
            checked_at: format!("2026-12-{day}T10:00:00Z").parse::<laravel::time::Timestamp>()?,
            success: true,
            latency_ms,
        })
        .await?;
        create!(Probe {
            slug: &slug,
            name,
            queue: "checks",
        })
        .await?;
        create!(User {
            name,
            email: format!("{slug}@example.com"),
            password: "password",
        })
        .await?;
        app.post("/admin/settings/channels")
            .json(json!({ "name": name, "type": "webhook", "minimum_open_seconds": "0", "config": { "url": "https://hooks.example.test/in" } }))
            .await
            .assert_redirect();

        let mut form = page_form(&slug);
        form["name"] = json!(name);
        app.post("/admin/status-pages").json(form).await.assert_redirect();
        let page = StatusPage::query()
            .filter(StatusPage::slug.eq(&slug))
            .first_or_fail()
            .await?;

        app.post("/admin/incidents")
            .json(json!({
                "status_page_id": page.id, "title": name, "status": "investigating", "impact": "major",
                "started_at": format!("2026-12-{day}T10:00:00Z"), "resolved_at": null, "monitor_ids": [], "updates": [],
            }))
            .await
            .assert_redirect();
        app.post("/admin/maintenance")
            .json(json!({
                "title": name, "message": "", "starts_at": format!("2099-01-{day}T10:00:00Z"),
                "ends_at": null, "applies_to_all": true, "monitor_ids": [],
            }))
            .await
            .assert_redirect();
        app.post("/admin/scheduled-reports")
            .json(json!({
                "name": name, "enabled": true, "type": "uptime", "cadence": "weekly", "send_time": "09:30",
                "weekday": "3", "day_of_month": 1, "scope": "all", "recipients": ["ops@example.com"],
                "monitor_ids": [], "tags": [],
            }))
            .await
            .assert_redirect();
    }

    for (path, list, field, sorts) in [
        (
            "monitors",
            "monitors",
            "name",
            &["name", "last_status_changed_at", "created_at"][..],
        ),
        (
            "history",
            "results",
            "monitor_name",
            &["monitor", "checked_at", "latency_ms"],
        ),
        ("incidents", "incidents", "title", &["title", "started_at"]),
        ("maintenance", "windows", "title", &["title", "starts_at"]),
        ("scheduled-reports", "reports", "name", &["name", "next_run_at"]),
        ("status-pages", "pages", "name", &["name", "updated_at"]),
        ("settings/channels", "channels", "name", &["name", "updated_at"]),
        ("settings/probes", "probes", "name", &["name", "slug"]),
        ("settings/users", "users", "name", &["name", "email", "created_at"]),
    ] {
        let first = format!("{list}.data.0.{field}");
        app.get(format!("/admin/{path}?q=zul"))
            .await
            .assert_inertia()
            .has_count(&format!("{list}.data"), 1)
            .equals(&first, "Zulu")
            .equals("filters.q", "zul");
        app.get(format!("/admin/{path}?sort={}&dir=desc", sorts[0]))
            .await
            .assert_inertia()
            .equals(&first, "Zulu");
        app.get(format!("/admin/{path}?sort={}&dir=asc", sorts[0]))
            .await
            .assert_inertia()
            .equals(&first, "Alpha");

        for sort in sorts.iter().chain(&["password"]) {
            app.get(format!("/admin/{path}?sort={sort}&dir=desc")).await.assert_ok();
        }
    }

    app.get("/admin/history?sort=latency_ms&dir=desc")
        .await
        .assert_inertia()
        .equals("results.data.0.latency_ms", 300);
    app.get("/admin/incidents?sort=started_at&dir=asc")
        .await
        .assert_inertia()
        .equals("incidents.data.0.title", "Alpha");

    let monitor = Monitor::query().first_or_fail().await?;
    app.get(format!("/admin/monitors/{}?sort=latency_ms&dir=asc", monitor.id))
        .await
        .assert_inertia()
        .equals("filters.sort", "latency_ms")
        .has_count("history.data", 1);

    Ok(())
}

#[laravel::test]
async fn selected_rows_can_be_deleted_together(app: Application) -> laravel::Result<()> {
    let kept = probe().await?;
    let mut probes = Vec::new();
    for slug in ["one", "two"] {
        let probe = create!(Probe {
            slug,
            name: slug,
            queue: "checks",
        })
        .await?;
        probes.push(probe.id);
    }

    app.delete("/admin/settings/probes")
        .json(json!({ "ids": [] }))
        .await
        .assert_invalid(&["ids"]);
    app.delete("/admin/settings/probes")
        .from("/admin/settings/probes?q=o")
        .json(json!({ "ids": probes }))
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("filters.q", "o")
        .flash("toast.message", "Deleted 2 probes.");
    assert_eq!(Probe::query().pluck(Probe::id).await?, [kept.id]);

    let channel = channel(&app, "webhook", json!({ "url": "https://hooks.example.test/in" })).await?;
    let page = status_page(&app, "acme", &[]).await?;
    let incident = create!(Incident {
        status_page: &page,
        title: "Outage",
        status: IncidentStatus::Investigating,
        impact: app::enums::IncidentImpact::Major,
        started_at: laravel::now(),
    })
    .await?;

    for (path, id) in [
        ("settings/channels", channel.id),
        ("incidents", incident.id),
        ("status-pages", page.id),
    ] {
        app.delete(format!("/admin/{path}"))
            .json(json!({ "ids": [id] }))
            .await
            .assert_redirect();
    }
    assert_eq!(NotificationChannel::query().count().await?, 0);
    assert_eq!(Incident::query().count().await?, 0);
    assert_eq!(StatusPage::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = managed_app)]
async fn managed_channels_cannot_be_deleted_together(app: Application) -> laravel::Result<()> {
    let channel = create!(NotificationChannel {
        name: "Ops",
        channel_type: app::enums::NotificationChannelType::Webhook,
        config: r#"{"url":"https://hooks.example.test/in"}"#,
    })
    .await?;

    app.delete("/admin/settings/channels")
        .json(json!({ "ids": [channel.id] }))
        .await
        .assert_forbidden();
    assert_eq!(NotificationChannel::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn old_settings_urls_redirect(app: Application) {
    for (from, to) in [
        ("general", ""),
        ("api-tokens", ""),
        ("notification-channels", "/channels"),
        ("notification-channels/create", "/channels/create"),
        ("notification-channels/abc/edit", "/channels/abc/edit"),
    ] {
        app.get(format!("/admin/settings/{from}"))
            .await
            .assert_redirect_to(format!("/admin/settings{to}"));
    }
}

#[laravel::test]
async fn the_monitor_form_saves_alert_policies_and_check_options(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let channel = channel(&app, "webhook", json!({ "url": "https://hooks.example.test/in" })).await?;
    let mut form = json!({
        "name": "Job", "type": "heartbeat", "interval_seconds": "60", "heartbeat_grace_seconds": "30",
        "channel_ids": [channel.id],
        "alert_policies": [{
            "channel_id": channel.id, "failure_threshold": "2", "success_threshold": "1",
            "send_on_resolved": false, "reminder_interval_seconds": "600",
        }],
    });

    app.post("/admin/monitors").json(&form).await.assert_redirect();
    let monitor = Monitor::query().first_or_fail().await?;
    assert_eq!(monitor.heartbeat_grace_seconds, 30);
    let base = format!("/admin/monitors/{}", monitor.id);

    app.get(format!("{base}/edit"))
        .await
        .assert_inertia()
        .equals("monitor.heartbeat_grace_seconds", 30)
        .equals(
            "monitor.alert_policies",
            json!([{
                "channel_id": channel.id, "failure_threshold": 2, "success_threshold": 1,
                "send_on_resolved": false, "reminder_interval_seconds": 600,
            }]),
        );

    form["alert_policies"][0]["failure_threshold"] = json!("0");
    app.put(&base)
        .json(&form)
        .await
        .assert_invalid(&["alert_policies.0.failure_threshold"]);

    form["alert_policies"][0]["failure_threshold"] = json!("5");
    form["alert_policies"][0]["reminder_interval_seconds"] = json!("");
    app.put(&base).json(&form).await.assert_redirect_to(&base);
    let link = monitor.notification_channels().joined().get().await?.remove(0).join;
    assert_eq!((link.failure_threshold, link.reminder_interval_seconds), (5, None));

    let mut udp = json!({
        "name": "UDP", "type": "udp", "target": "udp://host.test:9",
        "request_body": "xyz", "request_body_encoding": "hex",
    });
    app.post("/admin/monitors")
        .json(&udp)
        .await
        .assert_invalid(&["request_body"]);
    udp["request_body"] = json!("00ff");
    app.post("/admin/monitors").json(&udp).await.assert_redirect();
    let udp = Monitor::first_where(Monitor::name.eq("UDP")).await?.unwrap();
    assert_eq!(udp.request_body_encoding, app::enums::BodyEncoding::Hex);

    app.post("/admin/monitors")
        .json(json!({ "name": "Mail", "type": "tls", "target": "mail.test:2525", "starttls": "smtp" }))
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("monitor.starttls", "SMTP");

    Ok(())
}

#[laravel::test]
async fn new_conditions_are_validated_and_stored_ones_are_kept(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let monitor = monitor("API").await?;
    create!(MonitorCondition {
        monitor_id: monitor.id,
        expression: "[LEGACY] == 1",
        sort: 0,
    })
    .await?;
    let base = format!("/admin/monitors/{}", monitor.id);
    let form = |second: &str| json!({ "name": "API", "type": "http", "target": "https://example.com", "conditions": ["[LEGACY] == 1", second] });

    app.put(&base)
        .json(form("[BODY]status == ok"))
        .await
        .assert_invalid(&["conditions.1"]);
    app.put(&base)
        .json(form("has([BODY].status) == true"))
        .await
        .assert_redirect_to(&base);

    Ok(())
}

#[laravel::test]
async fn recent_checks_carry_their_error_and_probe(app: Application) -> laravel::Result<()> {
    let probe = probe().await?;
    let mut monitor = monitor("API").await?;
    let result = ProbeResult {
        success: false,
        message: Some("Connection refused".into()),
        ..ProbeResult::default()
    };
    record_check_result(&mut monitor, Some(probe.id), &result).await?;

    app.get("/admin/monitors")
        .await
        .assert_inertia()
        .equals("monitors.data.0.recent.0.message", "Connection refused")
        .equals("monitors.data.0.recent.0.probe", "East");
    app.get(format!("/admin/monitors/{}", monitor.id))
        .await
        .assert_inertia()
        .equals("monitor.recent.0.message", "Connection refused")
        .equals("monitor.recent.0.probe", "East");

    Ok(())
}

#[laravel::test]
async fn status_page_visibility_options_are_saved(app: Application) -> laravel::Result<()> {
    let mut form = page_form("acme");
    form["show_check_details"] = json!(true);
    form["show_tags"] = json!(true);
    form["show_maintenance_details"] = json!(true);
    app.post("/admin/status-pages").json(form).await.assert_redirect();

    let page = StatusPage::query().first_or_fail().await?;
    assert!(page.show_check_details && page.show_tags && page.show_maintenance_details);

    Ok(())
}
