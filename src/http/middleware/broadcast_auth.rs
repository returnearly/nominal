use laravel::auth::{Auth, Authenticate};
use laravel::http::middleware::PreventRequestForgery;
use laravel::http::{Next, Request, Response, middleware};

use crate::http::guards::SanctumTokens;
use crate::models::User;

/// Browsers subscribe with their session and need a CSRF token. A request with a bearer token
/// skips that check, because [`authenticate_subscriber`] then accepts only the token.
#[middleware]
pub async fn prevent_subscriber_forgery(request: Request, next: Next) -> laravel::Result<Response> {
    if request.bearer_token().is_some() {
        return Ok(next.run(request).await);
    }

    PreventRequestForgery::new().handle(request, next).await
}

/// Authenticates `/broadcasting/auth` with an API token or the admin session.
#[middleware]
pub async fn authenticate_subscriber(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if request.bearer_token().is_some() {
        return Authenticate::via::<SanctumTokens>().handle(request, next).await;
    }

    super::interface_auth::authenticate(&auth, &request).await?;

    Ok(next.run(request).await)
}
