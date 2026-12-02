use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::create_api_token;
use crate::config::Nominal;
use crate::http::handlers::admin::{interface_auth, require_admin};
use crate::models::{NotificationChannel, PersonalAccessToken, Probe, User};

pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    let config = laravel::config().section::<Nominal>().clone();

    let tokens = PersonalAccessToken::query()
        .order_by(PersonalAccessToken::created_at.desc())
        .get()
        .await?;
    let channels = NotificationChannel::query()
        .order_by(NotificationChannel::name.asc())
        .get()
        .await?;
    let probes = Probe::query().order_by(Probe::name.asc()).get().await?;
    let users = User::query().order_by(User::name.asc()).get().await?;

    Ok(inertia::render(
        "Settings/Index",
        props! {
            general => serde_json::json!({
                "interfaceAuth": interface_auth().as_str(),
                "apiManaged": config.api_managed,
                "probeRegion": config.probe_region,
                "metricsPrefix": Nominal::METRICS_PREFIX,
            }),
            tokens => tokens.into_iter().map(|token| serde_json::json!({
                "id": token.id.to_string(),
                "name": token.name,
                "last_used_at": token.last_used_at.map(|at| at.to_string()),
                "created_at": token.created_at.to_string(),
                "expires_at": token.expires_at.map(|at| at.to_string()),
            })).collect::<Vec<_>>(),
            channels => channels.into_iter().map(|channel| serde_json::json!({
                "id": channel.id,
                "name": channel.name,
                "type": channel.channel_type.as_str(),
                "destination": channel.destination(),
                "minimum_open_seconds": channel.minimum_open_seconds,
                "updated_at": channel.updated_at.to_string(),
            })).collect::<Vec<_>>(),
            probes => probes.into_iter().map(|probe| serde_json::json!({
                "id": probe.id,
                "slug": probe.slug,
                "name": probe.name,
                "queue": probe.queue,
                "enabled": probe.enabled,
                "is_default": probe.is_default,
            })).collect::<Vec<_>>(),
            users => users.into_iter().map(|user| serde_json::json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "created_at": user.created_at.to_string(),
            })).collect::<Vec<_>>(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateToken {
    #[validate(required, max_length(255))]
    name: String,
}

pub async fn store_token(
    Authenticated(user): Authenticated<User>,
    form: Valid<CreateToken>,
) -> laravel::Result<Redirect> {
    let plain = create_api_token(&user, &form.name).await?;

    Ok(Redirect::to("/admin/settings").with(
        "status",
        format!("Token created. Copy it now: {plain}"),
    ))
}

pub async fn destroy_token(auth: Auth<User>, Params(id): Params<String>) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    let token_id = id.parse::<i64>().map_err(|_| laravel::abort(404))?;

    if let Some(token) = PersonalAccessToken::query()
        .filter(PersonalAccessToken::id.eq(token_id))
        .first()
        .await?
    {
        token.delete().await?;
    }

    Ok(Redirect::to("/admin/settings").with("status", "Token revoked."))
}
