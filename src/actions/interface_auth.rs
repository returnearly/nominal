use laravel::auth::Auth;
use laravel::model::create;

use crate::config::Nominal;
use crate::models::User;

/// Signs visitors in as the configured anonymous operator when `INTERFACE_AUTH=none`.
pub async fn ensure_anonymous_operator(auth: &Auth<User>) -> laravel::Result<User> {
    if let Some(user) = auth.user().await? {
        return Ok(user);
    }

    let config = laravel::config().section::<Nominal>().clone();
    let email = config.operator_email.trim();
    let name = config.operator_name.trim();

    let user = match User::query().filter(User::email.eq(email)).first().await? {
        Some(user) => user,
        None => {
            create!(User {
                name: if name.is_empty() { "Operator" } else { name },
                email,
                password: laravel::str::random(32).as_str(),
                email_verified_at: laravel::now(),
            })
            .await?
        }
    };

    auth.login(&user).await?;

    Ok(user)
}

/// Creates or updates a Cloudflare Access user and signs them into the session.
pub async fn provision_cloudflare_user(
    auth: &Auth<User>,
    email: &str,
    name: Option<&str>,
) -> laravel::Result<User> {
    let email = email.trim().to_ascii_lowercase();
    laravel::abort_if(email.is_empty(), 401)?;

    let display = name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(email.as_str());

    let user = match User::query().filter(User::email.eq(&email)).first().await? {
        Some(mut user) => {
            if user.name != display {
                laravel::model::update!(user { name: display }).await?;
            }
            user
        }
        None => {
            create!(User {
                name: display,
                email: email.as_str(),
                password: laravel::str::random(32).as_str(),
                email_verified_at: laravel::now(),
            })
            .await?
        }
    };

    auth.login(&user).await?;

    Ok(user)
}
