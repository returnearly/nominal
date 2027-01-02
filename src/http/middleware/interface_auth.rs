use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};

use crate::actions::{ensure_anonymous_operator, provision_cloudflare_user};
use crate::config::{CloudflareAccess, Nominal};
use crate::enums::InterfaceAuth;
use crate::models::User;

/// Applies Nominal's `INTERFACE_AUTH` mode before admin routes run.
#[middleware]
pub async fn apply_interface_auth(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    authenticate(&auth, &request).await?;

    Ok(next.run(request).await)
}

pub(super) async fn authenticate(auth: &Auth<User>, request: &Request) -> laravel::Result<()> {
    let mode = laravel::config().section::<Nominal>().interface_auth;

    match mode {
        InterfaceAuth::None => {
            ensure_anonymous_operator(auth).await?;
        }
        InterfaceAuth::Login => {}
        InterfaceAuth::Cloudflare => {
            authenticate_cloudflare(request, auth).await?;
        }
    }

    Ok(())
}

/// Every request needs a valid assertion, so access ends with the Cloudflare Access session.
async fn authenticate_cloudflare(request: &Request, auth: &Auth<User>) -> laravel::Result<()> {
    let config = laravel::config().section::<CloudflareAccess>().clone();
    laravel::abort_unless(config.enabled && config.admin_enabled, 401)?;

    let Some(audience) = config
        .audience
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Err(laravel::abort(401));
    };

    let Some(assertion) = request.header(CloudflareAccess::HEADER) else {
        return Err(laravel::abort(401));
    };

    let claims = crate::http::cloudflare::validate_access_token(assertion, &config, audience).await?;
    let email = claims.user_email().ok_or_else(|| laravel::abort(401))?;

    provision_cloudflare_user(auth, email, claims.name.as_deref()).await?;

    Ok(())
}
