use app::models::User;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const ISSUER: &str = "https://team.cloudflareaccess.test";
const CERTS: &str = "team.cloudflareaccess.test/cdn-cgi/access/certs";

fn login_app() -> Application {
    app::testing::configure().with_env("INTERFACE_AUTH", "login").create()
}

fn cloudflare_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("INTERFACE_AUTH", "cloudflare"),
            ("CLOUDFLARE_TEAM_DOMAIN", ISSUER),
            ("CLOUDFLARE_ADMIN_AUD", "admin-aud"),
        ])
        .create()
}

fn jwks(kid: &str) -> Value {
    let n = include_str!("fixtures/cloudflare-test-key.n").trim();

    json!({ "keys": [{ "kid": kid, "kty": "RSA", "n": n, "e": "AQAB" }] })
}

fn claims() -> Value {
    json!({
        "iss": ISSUER,
        "aud": ["admin-aud"],
        "sub": "7335d417-61da-459d-899c-0a01c76a2f94",
        "email": "Ada.Lovelace@example.com",
        "exp": laravel::now().timestamp().as_second() + 600,
    })
}

fn sign(kid: &str, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_string());
    let key = EncodingKey::from_rsa_pem(include_bytes!("fixtures/cloudflare-test-key.pem")).unwrap();

    encode(&header, claims, &key).unwrap()
}

#[laravel::test(app = login_app)]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/admin/monitors").await.assert_redirect_to("/admin/login");
    app.get("/admin/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login");
}

#[laravel::test(app = login_app)]
async fn users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    let response = app
        .post("/admin/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    response.assert_redirect().assert_authenticated_as(&user);

    app.get("/admin/monitors")
        .with_cookies_from(&response)
        .await
        .assert_ok();

    app.post("/admin/logout")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/admin/login")
        .assert_guest();

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn cloudflare_users_are_provisioned_and_checked_on_every_request(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(CERTS, jwks("one"));
    let token = sign("one", &claims());

    let response = app
        .get("/admin/monitors")
        .header("cf-access-jwt-assertion", &token)
        .await;
    response.assert_ok();

    let user = User::query().first_or_fail().await?;
    assert_eq!(user.email, "ada.lovelace@example.com");
    assert_eq!(user.name, "Ada Lovelace");
    response.assert_authenticated_as(&user);

    app.get("/admin/monitors")
        .with_cookies_from(&response)
        .header("cf-access-jwt-assertion", &token)
        .await
        .assert_ok();
    http.assert_sent_count(1);

    app.get("/admin/monitors")
        .with_cookies_from(&response)
        .await
        .assert_status(401);

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn cloudflare_rejects_invalid_assertions(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(CERTS, jwks("one"));

    let mut wrong_audience = claims();
    wrong_audience["aud"] = json!(["other"]);
    let mut wrong_issuer = claims();
    wrong_issuer["iss"] = json!("https://evil.test");
    let mut expired = claims();
    expired["exp"] = json!(laravel::now().timestamp().as_second() - 600);
    let mut service = claims();
    service["sub"] = json!("");
    service["email"] = Value::Null;
    service["common_name"] = json!("abc.access");

    for claims in [wrong_audience, wrong_issuer, expired, service] {
        app.get("/admin/monitors")
            .header("cf-access-jwt-assertion", sign("one", &claims))
            .await
            .assert_status(401);
    }

    app.get("/admin/monitors")
        .header("cf-access-jwt-assertion", "not-a-jwt")
        .await
        .assert_status(401);

    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn cloudflare_refreshes_keys_once_for_an_unknown_key(app: Application) {
    let http = client::fake().with(CERTS, client::sequence().push(jwks("one")).push(jwks("two")));

    for (kid, status) in [("one", 200), ("two", 200), ("three", 401), ("four", 401)] {
        app.get("/admin/monitors")
            .header("cf-access-jwt-assertion", sign(kid, &claims()))
            .await
            .assert_status(status);
    }

    http.assert_sent_count(2);
}

#[tokio::test]
async fn trusted_proxies_come_from_the_environment() {
    let proxies = async |value: &str| {
        app::testing::unrefreshed()
            .with_env("TRUSTED_PROXIES", value)
            .create()
            .scope(async || {
                laravel::config()
                    .section::<app::config::Nominal>()
                    .trusted_proxies
                    .clone()
            })
            .await
    };

    assert!(proxies("").await.contains(&"10.0.0.0/8".to_string()));
    assert!(proxies("none").await.is_empty());
    assert_eq!(proxies("203.0.113.0/24, *").await, ["203.0.113.0/24", "*"]);
}
