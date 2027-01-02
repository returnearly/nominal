use app::enums::{IncidentImpact, IncidentStatus, MonitorStatus, MonitorType};
use app::models::{
    CheckResult, ConditionResult, Incident, IncidentUpdate, MaintenanceWindow, Monitor, Probe, StatusPage,
    StatusPageMonitor,
};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

async fn page(name: &str, slug: &str) -> laravel::Result<StatusPage> {
    create!(StatusPage {
        name,
        slug,
        published: true,
    })
    .await
}

async fn page_on(name: &str, slug: &str, domain: &str) -> laravel::Result<StatusPage> {
    create!(StatusPage {
        name,
        slug,
        custom_domain: domain,
        published: true,
    })
    .await
}

async fn monitor(name: &str, status: MonitorStatus, tags: &[&str]) -> laravel::Result<Monitor> {
    create!(Monitor {
        name,
        monitor_type: MonitorType::Http,
        target: "https://secret.internal/health",
        status,
        tags: Json(tags.iter().map(|tag| (*tag).to_string()).collect::<Vec<_>>()),
    })
    .await
}

async fn list(page: &StatusPage, monitor: &Monitor, public_name: Option<&str>) -> laravel::Result<()> {
    create!(StatusPageMonitor {
        status_page_id: page.id,
        monitor_id: monitor.id,
        public_name: public_name.map(String::from),
        sort: 0,
    })
    .await?;

    Ok(())
}

async fn incident(
    page: &StatusPage,
    title: &str,
    status: IncidentStatus,
    started_at: Timestamp,
) -> laravel::Result<Incident> {
    create!(Incident {
        status_page_id: page.id,
        title,
        status,
        impact: IncidentImpact::Minor,
        started_at,
    })
    .await
}

fn at(value: &str) -> Timestamp {
    format!("{value}Z").parse().unwrap()
}

fn hours(count: i64) -> SignedDuration {
    SignedDuration::from_hours(count)
}

#[laravel::test]
async fn the_app_host_home_page_redirects_to_the_admin(app: Application) {
    app.get("/").await.assert_redirect_to("/admin");
}

#[laravel::test]
async fn renders_a_published_page_without_monitor_targets(app: Application) -> laravel::Result<()> {
    let mut page = page("Acme Status", "acme").await?;
    laravel::model::update!(page {
        headline: "Customer services"
    })
    .await?;
    let monitor = monitor("Internal API", MonitorStatus::Up, &["core"]).await?;
    list(&page, &monitor, Some("API")).await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Acme Status")
        .assert_see("Customer services")
        .assert_see("All systems operational")
        .assert_see("API")
        .assert_see("Services")
        .assert_dont_see_html(r#"<li class="nm-tag">core</li>"#)
        .assert_dont_see("Internal API")
        .assert_dont_see("https://secret.internal/health");

    Ok(())
}

#[laravel::test]
async fn monitor_tiles_show_recent_checks_with_details(app: Application) -> laravel::Result<()> {
    let mut page = page("Acme Status", "acme").await?;
    laravel::model::update!(page { show_targets: true }).await?;
    let api = monitor("API", MonitorStatus::Down, &["core"]).await?;
    let mut off = monitor("Worker", MonitorStatus::Up, &[]).await?;
    laravel::model::update!(off { enabled: false }).await?;
    list(&page, &api, None).await?;
    list(&page, &off, None).await?;
    let probe = create!(Probe {
        slug: "east",
        name: "US East",
        queue: "checks.east",
    })
    .await?;

    create!(CheckResult {
        monitor_id: api.id,
        probe_id: probe.id,
        checked_at: at("2026-12-01T10:00:00"),
        success: true,
        latency_ms: 1500,
    })
    .await?;
    create!(CheckResult {
        monitor_id: api.id,
        probe_id: probe.id,
        checked_at: at("2026-12-01T10:01:00"),
        success: false,
        message: "Unexpected status",
        condition_results: Json(vec![ConditionResult {
            expression: "[STATUS] == 200".into(),
            passed: false,
            actual: 503.into(),
        }]),
    })
    .await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see_html("<span>1.5s</span>")
        .assert_dont_see("Unexpected status")
        .assert_dont_see("US East")
        .assert_dont_see("[STATUS] == 200");

    laravel::model::update!(page {
        show_check_details: true,
        show_tags: true,
    })
    .await?;

    let response = app.get("/status/acme").await;
    response
        .assert_ok()
        .assert_see_html(r#"<li class="nm-tag">core</li>"#)
        .assert_see_html("<span>https://secret.internal/health</span>")
        .assert_see_html(r#"data-status="down""#)
        .assert_see("Unhealthy")
        .assert_see_html(r#"data-status="disabled""#)
        .assert_see_html(r#"<span data-check="up" class="nm-beat-up">"#)
        .assert_see_html(r#"<span data-check="down" class="nm-beat-down">"#)
        .assert_see_html(r#"datetime="2026-12-01T10:01:00+00:00" data-local-time="datetime""#)
        .assert_see_html("<span>1.5s</span>")
        .assert_see_html("<span>n/a</span>")
        .assert_see_html("<span>Unexpected status</span>")
        .assert_see_html("<span>US East</span>")
        .assert_see("✗ [STATUS] == 200")
        .assert_see_html(r#"<div class="nm-range">"#);
    assert_eq!(response.text().matches(r#"data-check="empty""#).count(), 78);

    Ok(())
}

#[laravel::test]
async fn hides_unpublished_pages(app: Application) -> laravel::Result<()> {
    create!(StatusPage {
        name: "Draft",
        slug: "draft"
    })
    .await?;

    app.get("/status/draft").await.assert_not_found();
    app.get("/status/missing").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn shows_active_incidents_and_their_timeline(app: Application) -> laravel::Result<()> {
    let page = page("Acme Status", "acme").await?;
    let incident = incident(
        &page,
        "API latency",
        IncidentStatus::Investigating,
        laravel::now().timestamp(),
    )
    .await?;
    create!(IncidentUpdate {
        incident_id: incident.id,
        status: IncidentStatus::Investigating,
        message: "We are looking into elevated latency.",
        posted_at: laravel::now().timestamp(),
    })
    .await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Active incidents")
        .assert_see("API latency")
        .assert_see("Minor impact")
        .assert_see("We are looking into elevated latency.");

    let affected = monitor("Internal API", MonitorStatus::Down, &[]).await?;
    list(&page, &affected, Some("Public API")).await?;
    incident.monitors().attach(&affected).await?;

    app.get(format!("/status/acme/incidents/{}", incident.id))
        .await
        .assert_ok()
        .assert_see("Public API")
        .assert_dont_see("Internal API")
        .assert_see("API latency")
        .assert_see("We are looking into elevated latency.")
        .assert_see("Investigating");

    let other = page_on("Other", "other", "status.other.test").await?;
    let foreign = self::incident(
        &other,
        "Secret",
        IncidentStatus::Investigating,
        laravel::now().timestamp(),
    )
    .await?;
    app.get(format!("/status/acme/incidents/{}", foreign.id))
        .await
        .assert_not_found();
    app.get("/status/acme/incidents/not-a-uuid").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn lists_upcoming_maintenance_separately(app: Application) -> laravel::Result<()> {
    let mut page = page("Acme Status", "acme").await?;
    let monitor = monitor("API", MonitorStatus::Up, &[]).await?;
    list(&page, &monitor, None).await?;
    let window = create!(MaintenanceWindow {
        title: "Cluster upgrade",
        message: "Brief failover window.",
        starts_at: laravel::now().timestamp() + hours(2),
        ends_at: laravel::now().timestamp() + hours(3),
    })
    .await?;
    window.monitors().attach(&monitor).await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Maintenance window")
        .assert_dont_see("Cluster upgrade")
        .assert_dont_see("Brief failover window.");

    laravel::model::update!(page {
        show_maintenance_details: true
    })
    .await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Scheduled maintenance")
        .assert_see("Cluster upgrade")
        .assert_see("Brief failover window.")
        .assert_see("All systems operational")
        .assert_see("Services")
        .assert_dont_see_html(">Maintenance</h2>");

    incident(
        &page,
        "Database upgrade",
        IncidentStatus::Scheduled,
        laravel::now().timestamp() + hours(24),
    )
    .await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Database upgrade")
        .assert_see("Under maintenance")
        .assert_dont_see("Active incidents");

    Ok(())
}

#[laravel::test]
async fn monitors_under_maintenance_are_not_outages(app: Application) -> laravel::Result<()> {
    let mut page = page("Acme Status", "acme").await?;
    let monitor = monitor("Payments API", MonitorStatus::Down, &["core"]).await?;
    list(&page, &monitor, Some("API")).await?;
    create!(MaintenanceWindow {
        title: "Site-wide maintenance",
        message: "All checks paused.",
        starts_at: laravel::now().timestamp() - hours(1),
        applies_to_all: true,
    })
    .await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Maintenance window")
        .assert_dont_see("Site-wide maintenance")
        .assert_dont_see("All checks paused.");

    laravel::model::update!(page {
        show_maintenance_details: true
    })
    .await?;

    app.get("/status/acme")
        .await
        .assert_ok()
        .assert_see("Under maintenance")
        .assert_see_html(">Maintenance</h2>")
        .assert_see("Site-wide maintenance")
        .assert_see("All checks paused.")
        .assert_dont_see("Major outage")
        .assert_dont_see("Partial outage");

    Ok(())
}

#[laravel::test]
async fn requires_a_password_before_showing_a_protected_page(app: Application) -> laravel::Result<()> {
    create!(StatusPage {
        name: "Private Status",
        slug: "private",
        published: true,
        password: "secret",
    })
    .await?;

    let gate = app.get("/status/private").await;
    gate.assert_ok()
        .assert_see("This status page is password protected.")
        .assert_see_html("action=\"http://nominal.test/status/private/unlock\"")
        .assert_dont_see("All systems operational");

    app.post("/status/private/unlock")
        .with_cookies_from(&gate)
        .form([("password", "nope")])
        .await
        .assert_unprocessable()
        .assert_see("That password is incorrect.");

    let unlocked = app
        .post("/status/private/unlock")
        .with_cookies_from(&gate)
        .form([("password", "secret")])
        .await;
    unlocked.assert_redirect_to("/status/private");

    app.get("/status/private")
        .with_cookies_from(&unlocked)
        .await
        .assert_ok()
        .assert_see("Private Status")
        .assert_see("All systems operational");

    app.post("/status/missing/unlock")
        .form([("password", "x")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn serves_only_its_page_on_a_custom_domain(app: Application) -> laravel::Result<()> {
    let page = page_on("Acme Status", "acme", "status.acme.test").await?;
    let other = page_on("Other Status", "other", "status.other.test").await?;
    let edge = incident(
        &page,
        "Edge outage",
        IncidentStatus::Investigating,
        laravel::now().timestamp(),
    )
    .await?;
    let foreign = incident(
        &other,
        "Secret incident",
        IncidentStatus::Investigating,
        laravel::now().timestamp(),
    )
    .await?;
    let monitor = monitor("API", MonitorStatus::Up, &[]).await?;

    app.get("http://status.acme.test/")
        .await
        .assert_ok()
        .assert_see("Acme Status")
        .assert_see("Edge outage")
        .assert_see_html(&format!("href=\"http://status.acme.test/incidents/{}\"", edge.id))
        .assert_dont_see("Other Status")
        .assert_dont_see_html("/admin")
        .assert_dont_see_html("/status/");

    app.get("http://STATUS.ACME.TEST:8443/")
        .await
        .assert_ok()
        .assert_see("Acme Status");

    app.get(format!("http://status.acme.test/incidents/{}", edge.id))
        .await
        .assert_ok()
        .assert_see("Edge outage");

    app.get(format!("http://status.acme.test/incidents/{}", foreign.id))
        .await
        .assert_not_found()
        .assert_dont_see("Secret incident");

    for path in [
        "/status/acme".to_string(),
        "/status/other".into(),
        format!("/status/acme/incidents/{}", edge.id),
        "/incidents/not-a-uuid".into(),
        format!("/incidents/{}/edit", edge.id),
        "/unlock".into(),
        "/admin".into(),
        "/metrics".into(),
        format!("/embed/badges/{}/status.svg", monitor.id),
        "/api/heartbeat/token".into(),
    ] {
        app.get(format!("http://status.acme.test{path}"))
            .await
            .assert_not_found();
    }

    app.post("http://status.acme.test/").await.assert_not_found();
    app.post("http://status.acme.test/graphql")
        .json(json!({ "query": "{ statusPages { slug } }" }))
        .await
        .assert_not_found();

    app.get("http://status.other.test/")
        .await
        .assert_ok()
        .assert_see("Other Status")
        .assert_dont_see("Acme Status");

    app.get("http://nominal.test/").await.assert_redirect_to("/admin");
    app.get("http://nominal.test/status/acme")
        .await
        .assert_ok()
        .assert_see("Acme Status");
    app.get("http://nominal.test/up").await.assert_ok();
    app.get("http://monitoring.test/status/other")
        .await
        .assert_ok()
        .assert_see("Other Status");

    app.get("http://status.acme.test/admin")
        .header("x-forwarded-host", "nominal.test")
        .await
        .assert_not_found();
    app.get("http://nominal.test/admin")
        .header("x-forwarded-host", "status.acme.test")
        .await
        .assert_not_found();
    app.get("http://nominal.test/admin")
        .with_ip([100, 64, 0, 2])
        .header("x-forwarded-host", "status.acme.test")
        .await
        .assert_not_found();
    // Callers outside the trusted networks can't choose the host.
    app.get("http://nominal.test/admin")
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-host", "status.acme.test")
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn unpublished_custom_domains_are_not_served(app: Application) -> laravel::Result<()> {
    create!(StatusPage {
        name: "Draft",
        slug: "acme",
        custom_domain: "status.acme.test",
    })
    .await?;

    app.get("http://status.acme.test/").await.assert_not_found();
    app.get("http://status.acme.test/status/acme").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn accepts_the_password_on_a_custom_domain(app: Application) -> laravel::Result<()> {
    create!(StatusPage {
        name: "Private Status",
        slug: "private",
        custom_domain: "status.acme.test",
        published: true,
        password: "secret",
    })
    .await?;

    let gate = app.get("http://status.acme.test/").await;
    gate.assert_ok()
        .assert_see("This status page is password protected.")
        .assert_see_html("action=\"http://status.acme.test/unlock\"");

    app.post("http://status.acme.test/unlock")
        .with_cookies_from(&gate)
        .form([("password", "nope")])
        .await
        .assert_unprocessable()
        .assert_see("That password is incorrect.");

    let unlocked = app
        .post("http://status.acme.test/unlock")
        .with_cookies_from(&gate)
        .form([("password", "secret")])
        .await;
    unlocked.assert_redirect_to("/");

    app.get("http://status.acme.test/")
        .with_cookies_from(&unlocked)
        .await
        .assert_ok()
        .assert_see("All systems operational");

    Ok(())
}

#[laravel::test]
async fn renders_times_for_the_browser_to_localize(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-11-29T14:30:00"));

    let page = page("Acme Status", "acme").await?;
    let monitor = monitor("API", MonitorStatus::Up, &[]).await?;
    list(&page, &monitor, None).await?;
    create!(CheckResult {
        monitor_id: monitor.id,
        checked_at: at("2026-11-29T13:05:45"),
        success: true,
        latency_ms: 1_250,
    })
    .await?;
    incident(
        &page,
        "Database upgrade",
        IncidentStatus::Scheduled,
        at("2026-11-30T09:00:00"),
    )
    .await?;

    for (title, starts, ends) in [
        ("Active maintenance", "2026-11-29T14:00:00", "2026-11-29T18:00:00"),
        ("Cluster upgrade", "2026-11-30T01:00:00", "2026-11-30T03:00:00"),
    ] {
        let window = create!(MaintenanceWindow {
            title,
            starts_at: at(starts),
            ends_at: at(ends),
        })
        .await?;
        window.monitors().attach(&monitor).await?;
    }

    let mut resolved = incident(
        &page,
        "Checkout errors",
        IncidentStatus::Resolved,
        at("2026-11-29T12:15:00"),
    )
    .await?;
    laravel::model::update!(resolved {
        resolved_at: at("2026-11-29T13:45:00")
    })
    .await?;
    create!(IncidentUpdate {
        incident_id: resolved.id,
        status: IncidentStatus::Resolved,
        message: "Traffic has recovered.",
        posted_at: at("2026-11-29T12:20:00"),
    })
    .await?;

    let html = app.get("/status/acme").await.assert_ok().text();

    for expected in [
        "datetime=\"2026-11-29T14:30:00+00:00\"",
        "datetime=\"2026-11-29T13:05:45+00:00\"",
        "datetime=\"2026-11-30T09:00:00+00:00\"",
        "datetime=\"2026-11-29T18:00:00+00:00\"",
        "datetime=\"2026-11-30T01:00:00+00:00\"",
        "data-local-time=\"day\"",
        "data-local-time=\"datetime\"",
        "Sun, Nov 29, 2026 2:30 PM",
        "Sun, Nov 29, 2026 6:00 PM",
        "Mon, Nov 30, 2026 1:00 AM",
        "Mon, Nov 30, 2026 9:00 AM",
        "2026-11-29 13:05:45",
        "1.25s",
        "Past incidents",
        "localizeStatusTimes",
    ] {
        assert!(html.contains(expected), "missing {expected:?}");
    }

    let incident = app
        .get(format!("/status/acme/incidents/{}", resolved.id))
        .await
        .assert_ok()
        .text();

    for expected in [
        "datetime=\"2026-11-29T12:15:00+00:00\"",
        "datetime=\"2026-11-29T13:45:00+00:00\"",
        "datetime=\"2026-11-29T12:20:00+00:00\"",
        "Sun, Nov 29, 2026 12:15 PM",
        "Sun, Nov 29, 2026 1:45 PM",
        "Sun, Nov 29, 2026 12:20 PM",
        "Traffic has recovered.",
        "localizeStatusTimes",
    ] {
        assert!(incident.contains(expected), "missing {expected:?}");
    }

    Ok(())
}

#[laravel::test]
async fn password_attempts_are_limited(app: Application) -> laravel::Result<()> {
    create!(StatusPage {
        name: "Private Status",
        slug: "private",
        custom_domain: "status.acme.test",
        published: true,
        password: "secret",
    })
    .await?;

    for _ in 0..10 {
        app.post("/status/private/unlock")
            .form([("password", "nope")])
            .await
            .assert_unprocessable();
    }

    app.post("/status/private/unlock")
        .form([("password", "secret")])
        .await
        .assert_status(429);
    app.post("http://status.acme.test/unlock")
        .form([("password", "secret")])
        .await
        .assert_status(429);

    Ok(())
}
