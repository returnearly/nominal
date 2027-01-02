use laravel::auth::Auth;
use laravel::model::create;
use laravel::str::Str;

use crate::config::Nominal;
use crate::models::User;

/// Signs visitors in as the configured anonymous operator when `INTERFACE_AUTH=none`.
pub async fn ensure_anonymous_operator(auth: &Auth<User>) -> laravel::Result<User> {
    if let Some(user) = auth.user().await? {
        return Ok(user);
    }

    let config = laravel::config().section::<Nominal>().clone();
    let email = config.operator_email.trim();
    let name = match config.operator_name.trim() {
        "" => "Operator",
        name => name,
    };
    let user = find_or_provision(email, name).await?;

    auth.login(&user).await?;

    Ok(user)
}

/// Finds or creates the user behind a Cloudflare Access identity and signs them in.
pub async fn provision_cloudflare_user(auth: &Auth<User>, email: &str, name: Option<&str>) -> laravel::Result<User> {
    let email = email.trim().to_ascii_lowercase();
    laravel::abort_if(email.is_empty(), 401)?;

    if let Some(user) = auth.user().await?
        && user.email == email
    {
        return Ok(user);
    }

    let name = match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_string(),
        None => email
            .split('@')
            .next()
            .unwrap_or_default()
            .replace(['.', '_', '-'], " ")
            .headline(),
    };
    let user = find_or_provision(&email, &name).await?;

    auth.login(&user).await?;

    Ok(user)
}

async fn find_or_provision(email: &str, name: &str) -> laravel::Result<User> {
    if let Some(user) = User::query().filter(User::email.eq(email)).first().await? {
        return Ok(user);
    }

    User::first_or_create(
        User::email.eq(email),
        create!(User {
            name,
            password: laravel::str::random(32).as_str(),
            email_verified_at: laravel::now(),
            ..
        }),
    )
    .await
}
