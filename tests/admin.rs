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
