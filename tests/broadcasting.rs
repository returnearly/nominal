use app::actions::create_api_token;
use app::models::User;
use laravel::testing::prelude::*;

fn app_with(interface_auth: &str) -> Application {
    app::testing::configure()
        .with_envs([
            ("INTERFACE_AUTH", interface_auth),
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "nominal"),
            ("REVERB_APP_KEY", "public-key"),
            ("REVERB_APP_SECRET", "secret"),
        ])
        .create()
}

fn login_app() -> Application {
    app_with("login")
}

fn cloudflare_app() -> Application {
    app_with("cloudflare")
}

const SUBSCRIPTION: [(&str, &str); 2] = [("socket_id", "123.456"), ("channel_name", "private-monitors")];

#[laravel::test(app = login_app)]
async fn api_tokens_and_sessions_can_subscribe(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_api_token(&user, "dashboard").await?;

    let grant = app
        .post("/broadcasting/auth")
        .token(&token)
        .header("sec-fetch-site", "cross-site")
        .form(SUBSCRIPTION)
        .await
        .assert_ok()
        .json();
    assert!(grant["auth"].as_str().unwrap().starts_with("public-key:"));

    app.post("/broadcasting/auth")
        .acting_as(&user)
        .form(SUBSCRIPTION)
        .await
        .assert_ok();

    app.post("/broadcasting/auth")
        .form(SUBSCRIPTION)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = login_app)]
async fn a_bearer_token_never_falls_back_to_the_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let session = app
        .post("/admin/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    session.assert_authenticated_as(&user);

    app.post("/broadcasting/auth")
        .with_cookies_from(&session)
        .token("1|not-a-real-token")
        .header("accept", "application/json")
        .form(SUBSCRIPTION)
        .await
        .assert_unauthorized();

    app.post("/broadcasting/auth")
        .with_cookies_from(&session)
        .header("sec-fetch-site", "cross-site")
        .form(SUBSCRIPTION)
        .await
        .assert_header("X-CSRF-Error", "token-mismatch");

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn api_tokens_work_beside_cloudflare_access(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_api_token(&user, "dashboard").await?;

    app.post("/broadcasting/auth")
        .token(&token)
        .form(SUBSCRIPTION)
        .await
        .assert_ok();
    app.post("/broadcasting/auth")
        .header("accept", "application/json")
        .form(SUBSCRIPTION)
        .await
        .assert_unauthorized();

    Ok(())
}
