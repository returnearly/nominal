pub mod auth;
pub mod history;
pub mod incidents;
pub mod maintenance;
pub mod monitors;
pub mod scheduled_reports;
pub mod settings;
pub mod status_pages;

use laravel::auth::Auth;
use serde::Serialize;

use crate::actions::ensure_anonymous_operator;
use crate::config::Nominal;
use crate::enums::InterfaceAuth;
use crate::models::User;

#[derive(Serialize)]
pub struct SharedUser {
    pub id: i64,
    pub name: String,
    pub email: String,
}

impl From<&User> for SharedUser {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
        }
    }
}

pub fn nominal_config() -> Nominal {
    laravel::config().section::<Nominal>().clone()
}

pub fn interface_auth() -> InterfaceAuth {
    nominal_config().interface_auth
}

pub async fn require_admin(auth: &Auth<User>) -> laravel::Result<User> {
    if let Some(user) = auth.user().await? {
        return Ok(user);
    }

    match interface_auth() {
        InterfaceAuth::None => ensure_anonymous_operator(auth).await,
        InterfaceAuth::Login | InterfaceAuth::Cloudflare => Err(laravel::abort(401)),
    }
}

pub fn option_list(
    items: impl IntoIterator<Item = (&'static str, &'static str)>,
) -> Vec<serde_json::Value> {
    items
        .into_iter()
        .map(|(value, label)| serde_json::json!({ "value": value, "label": label }))
        .collect()
}
