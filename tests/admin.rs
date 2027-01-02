use app::enums::HttpMethod;
use app::models::{Monitor, MonitorCondition};
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admin_monitors_index_renders_for_anonymous_operator(app: Application) -> laravel::Result<()> {
    app.get("/admin/monitors")
        .header("Host", "nominal.test")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Monitors/Index");

    Ok(())
}

#[laravel::test]
async fn admin_settings_renders(app: Application) -> laravel::Result<()> {
    app.get("/admin/settings")
        .header("Host", "nominal.test")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index");

    Ok(())
}

#[laravel::test]
async fn public_home_redirects_to_admin_on_app_host(app: Application) -> laravel::Result<()> {
    app.get("/")
        .header("Host", "nominal.test")
        .await
        .assert_redirect_to("/admin");

    Ok(())
}

#[laravel::test]
async fn monitors_can_be_created_and_edited_with_blank_optional_fields(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let form = |body: &'static str, tags: &'static str| {
        [
            ("name", "API"),
            ("type", "graphql"),
            ("target", "https://example.com/graphql"),
            ("method", ""),
            ("description", ""),
            ("tags", tags),
            ("request_body", body),
            ("conditions", ""),
            ("interval_seconds", "60"),
            ("timeout_seconds", "10"),
            ("ip_family", "any"),
            ("enabled", "1"),
            ("follow_redirects", "1"),
            ("verify_tls", "1"),
        ]
    };

    app.get("/admin/monitors/create")
        .await
        .assert_inertia()
        .component("Monitors/Form");

    app.post("/admin/monitors")
        .form(form("{ ping }", "api, prod"))
        .await
        .assert_redirect();

    let monitor = Monitor::query().first_or_fail().await?;
    assert_eq!(monitor.method, Some(HttpMethod::Post));
    assert_eq!(monitor.request_body.as_deref(), Some("{ ping }"));
    assert_eq!(monitor.tag_list(), ["api", "prod"]);
    assert_eq!(monitor.conditions().pluck(MonitorCondition::expression).await?.len(), 2);

    app.put(format!("/admin/monitors/{}", monitor.id))
        .form(form("", ""))
        .await
        .assert_redirect();

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.request_body, None);
    assert!(monitor.tag_list().is_empty());

    Ok(())
}

#[laravel::test]
async fn only_heartbeat_monitors_may_omit_the_target(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();

    app.post("/admin/monitors")
        .form([("name", "Site"), ("type", "http"), ("target", "")])
        .await
        .assert_invalid(&["target"]);

    app.post("/admin/monitors")
        .form([("name", "Backup"), ("type", "heartbeat"), ("target", "")])
        .await
        .assert_redirect();

    let monitor = Monitor::query().first_or_fail().await?;
    assert!(monitor.target.starts_with("/api/heartbeat/"));
    assert!(!monitor.enabled);

    Ok(())
}
