use laravel::auth::{Auth, RedirectIfAuthenticated};
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::enums::InterfaceAuth;
use crate::http::handlers::admin::{interface_auth, require_admin};
use crate::models::User;

#[laravel::auth::page(login)]
pub async fn login_form(auth: Auth<User>) -> laravel::Result<Response> {
    if auth.check().await? || interface_auth() != InterfaceAuth::Login {
        return Ok(Redirect::to("/admin/monitors").into_response());
    }

    Ok(inertia::render("Auth/Login", props! {}).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn login(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    laravel::abort_unless(interface_auth() == InterfaceAuth::Login, 404)?;

    auth.attempt(&form.email, &form.password)
        .remember(form.remember)
        .await?;

    Ok(Redirect::intended(monitors_home, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    let _ = require_admin(&auth).await?;
    auth.logout().await?;

    Ok(redirect!(login_form))
}

#[laravel::auth::page(home)]
pub async fn monitors_home() -> Redirect {
    Redirect::to("/admin/monitors")
}

#[allow(dead_code)]
fn _guest_guard() -> RedirectIfAuthenticated {
    RedirectIfAuthenticated
}
