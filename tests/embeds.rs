use app::actions::{create_api_token, record_check_result};
use app::checking::ProbeResult;
use app::enums::MonitorType;
use app::models::{Monitor, Probe, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn monitor() -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Say \"API\"",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
    })
    .await
}

fn result(success: bool, latency_ms: i64) -> ProbeResult {
    ProbeResult {
        success,
        connected: success,
        latency_ms: Some(latency_ms),
        ..ProbeResult::default()
    }
}

fn metrics_token_app() -> Application {
    app::testing::configure()
        .with_env("NOMINAL_METRICS_TOKEN", "scrape-me")
        .create()
}

fn public_metrics_app() -> Application {
    app::testing::configure()
        .with_env("NOMINAL_METRICS_PUBLIC", "true")
        .create()
}

#[laravel::test(app = metrics_token_app)]
async fn metrics_accept_the_configured_token(app: Application) {
    app.get("/metrics").await.assert_status(401);
    app.get("/metrics").token("wrong").await.assert_status(401);
    app.get("/metrics").token("scrape-me").await.assert_ok();
}

#[laravel::test(app = public_metrics_app)]
async fn metrics_can_be_made_public(app: Application) {
    app.get("/metrics").await.assert_ok();
}

#[laravel::test]
async fn metrics_render_recorded_checks_as_prometheus_text(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_api_token(&user, "prometheus").await?;

    app.get("/metrics")
        .await
        .assert_status(401)
        .assert_header("www-authenticate", "Bearer");
    app.get("/metrics").token("1|nope").await.assert_status(401);
    app.get("/metrics")
        .token(&token)
        .await
        .assert_ok()
        .assert_header("content-type", "text/plain; version=0.0.4; charset=utf-8");

    let mut monitor = monitor().await?;
    let probe = create!(Probe {
        slug: "eu-west",
        name: "EU West",
        queue: "probe-eu-west",
        enabled: true,
    })
    .await?;

    record_check_result(&mut monitor, None, &result(true, 120)).await?;
    record_check_result(&mut monitor, None, &result(true, 80)).await?;
    record_check_result(&mut monitor, Some(probe.id), &result(false, 900)).await?;

    let body = app.get("/metrics").token(&token).await.assert_ok().text();
    let labels = r#"monitor="Say \"API\"",region="web",type="http""#;

    for line in [
        "# HELP nominal_check_latency_ms Nominal gauge.",
        "# TYPE nominal_check_latency_ms gauge",
        &format!("nominal_check_latency_ms{{{labels}}} 80"),
        "# TYPE nominal_monitor_up gauge",
        &format!("nominal_monitor_up{{{labels}}} 1"),
        r#"nominal_monitor_up{monitor="Say \"API\"",region="eu-west",type="http"} 0"#,
        "# TYPE nominal_results_total counter",
        r#"nominal_results_total{monitor="Say \"API\"",region="web",success="true",type="http"} 2"#,
        r#"nominal_results_total{monitor="Say \"API\"",region="eu-west",success="false",type="http"} 1"#,
    ] {
        assert!(
            body.lines().any(|candidate| candidate == line),
            "missing {line:?} in\n{body}"
        );
    }

    let latency = body.find("# HELP nominal_check_latency_ms").unwrap();
    let up = body.find("# HELP nominal_monitor_up").unwrap();
    let total = body.find("# HELP nominal_results_total").unwrap();
    assert!(latency < up && up < total);

    Ok(())
}

#[laravel::test]
async fn status_badges_render_svg_and_shields_json(app: Application) -> laravel::Result<()> {
    let mut monitor = monitor().await?;
    let path = format!("/embed/badges/{}", monitor.id);

    let svg = app
        .get(format!("{path}/status.svg"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml; charset=utf-8")
        .assert_header("cache-control", "public, max-age=60")
        .assert_header("access-control-allow-origin", "*")
        .text();

    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("aria-label=\"status: pending\""));

    record_check_result(&mut monitor, None, &result(true, 120)).await?;

    app.get(format!("{path}/status.json"))
        .await
        .assert_ok()
        .assert_json(json!({
            "schemaVersion": 1,
            "label": "status",
            "message": "healthy",
            "color": "brightgreen",
            "status": "up",
        }));

    Ok(())
}

#[laravel::test]
async fn windowed_badges(app: Application) -> laravel::Result<()> {
    let mut monitor = monitor().await?;
    let path = format!("/embed/badges/{}", monitor.id);

    app.get(format!("{path}/uptime")).await.assert_ok().assert_json(json!({
        "schemaVersion": 1,
        "label": "uptime 24h",
        "message": "n/a",
        "color": "lightgrey",
        "uptime": null,
        "period": "24h",
        "samples": 0,
    }));

    for (success, latency) in [(true, 100), (true, 200), (true, 300), (false, 1_400)] {
        record_check_result(&mut monitor, None, &result(success, latency)).await?;
    }

    app.get(format!("{path}/uptime/7d/badge.json"))
        .await
        .assert_ok()
        .assert_json_path("label", "uptime 7d")
        .assert_json_path("message", "75%")
        .assert_json_path("color", "orange")
        .assert_json_path("uptime", 0.75)
        .assert_json_path("samples", 4);

    app.get(format!("{path}/latency/1h"))
        .await
        .assert_ok()
        .assert_json_path("message", "500ms")
        .assert_json_path("color", "yellow")
        .assert_json_path("latency_ms", 500);

    let svg = app
        .get(format!("{path}/latency/badge.svg"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml; charset=utf-8")
        .text();
    assert!(svg.contains("aria-label=\"latency 24h: 500ms\""));

    app.get(format!("{path}/uptime/91d")).await.assert_not_found();
    app.get(format!("{path}/uptime/1w")).await.assert_not_found();
    app.get(format!("{path}/status")).await.assert_not_found();
    app.get(format!("{path}/downtime/badge.svg")).await.assert_not_found();
    app.get("/embed/badges/not-a-uuid/status.svg").await.assert_not_found();

    monitor.soft_delete().await?;
    app.get(format!("{path}/status.svg")).await.assert_not_found();

    Ok(())
}
