use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::config::Nominal;
use crate::enums::InterfaceAuth;
use crate::http::handlers::admin::SharedUser;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let config = laravel::config().section::<Nominal>().clone();
        let user = request.user::<User>().await?;
        let status = request
            .session()
            .ok()
            .and_then(|session| session.get::<String>("status"));

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => status.clone(),
            auth => serde_json::json!({
                "user": user.as_ref().map(SharedUser::from),
                "interfaceAuth": config.interface_auth.as_str(),
            }),
            nominal => serde_json::json!({
                "apiManaged": config.api_managed,
                "probeRegion": config.probe_region,
            }),
            flash => serde_json::json!({
                "toast": status,
            }),
            interfaceAuth => match config.interface_auth {
                InterfaceAuth::None => "none",
                InterfaceAuth::Login => "login",
                InterfaceAuth::Cloudflare => "cloudflare",
            },
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
