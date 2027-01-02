use laravel::config::broadcasting::ConnectionConfig;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::Nominal;
use crate::config::services::ReverbClient;
use crate::http::handlers::admin::SharedUser;
use crate::models::User;

pub struct HandleInertiaRequests;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Auth {
    user: Option<SharedUser>,
    interface_auth: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Instance {
    api_managed: bool,
    probe_region: String,
    reverb: Option<Reverb>,
}

#[derive(Serialize)]
struct Reverb {
    key: String,
    host: String,
    port: u16,
    scheme: String,
}

impl Reverb {
    fn current() -> Option<Self> {
        let config = laravel::config();
        let ConnectionConfig::Reverb(reverb) = config.broadcasting.connections.get(&config.broadcasting.default)?
        else {
            return None;
        };
        let endpoint = url::Url::parse(&reverb.endpoint).ok()?;
        let client = config.section::<ReverbClient>();
        let scheme = client.scheme.clone().unwrap_or_else(|| endpoint.scheme().to_string());

        Some(Self {
            key: reverb.key.clone(),
            host: client.host.clone().or_else(|| endpoint.host_str().map(String::from))?,
            port: client
                .port
                .or_else(|| {
                    client
                        .scheme
                        .as_ref()
                        .map(|scheme| if scheme == "https" { 443 } else { 80 })
                })
                .or_else(|| endpoint.port_or_known_default())?,
            scheme,
        })
    }
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let config = laravel::config();
        let nominal = config.section::<Nominal>();
        let user = request.user::<User>().await?;

        Ok(props! {
            name => config.app.name.clone(),
            auth => Auth {
                user: user.as_ref().map(SharedUser::from),
                interface_auth: nominal.interface_auth.as_str(),
            },
            nominal => Instance {
                api_managed: nominal.api_managed,
                probe_region: nominal.probe_region.clone(),
                reverb: Reverb::current(),
            },
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
