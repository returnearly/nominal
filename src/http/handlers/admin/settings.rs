use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{Choice, nominal_config, toast};
use crate::actions::create_api_token;
use crate::config::Nominal;
use crate::models::{PersonalAccessToken, User};

#[derive(Serialize)]
struct General {
    interface_auth: &'static str,
    operator_name: String,
    operator_email: String,
    api_managed: bool,
    probe_region: String,
    metrics_prefix: &'static str,
}

#[derive(Serialize)]
struct TokenRow {
    id: i64,
    name: String,
    user: Option<String>,
    last_used_at: Option<Timestamp>,
    created_at: Timestamp,
}

pub async fn index() -> laravel::Result<Page> {
    let config = nominal_config();
    let users = User::query().order_by(User::email.asc()).get().await?;
    let emails: HashMap<i64, &str> = users.iter().map(|user| (user.id, user.email.as_str())).collect();

    let tokens: Vec<TokenRow> = PersonalAccessToken::query()
        .order_by(PersonalAccessToken::created_at.desc())
        .order_by(PersonalAccessToken::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|token| TokenRow {
            id: token.id,
            user: emails.get(&token.tokenable_id).map(|email| (*email).to_string()),
            name: token.name,
            last_used_at: token.last_used_at,
            created_at: token.created_at,
        })
        .collect();
    let users: Vec<Choice> = users.into_iter().map(|user| Choice::new(user.id, user.email)).collect();

    Ok(inertia::render(
        "Settings/Index",
        props! {
            general => General {
                interface_auth: config.interface_auth.as_str(),
                operator_name: config.operator_name,
                operator_email: config.operator_email,
                api_managed: config.api_managed,
                probe_region: config.probe_region,
                metrics_prefix: Nominal::METRICS_PREFIX,
            },
            tokens,
            users,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateToken {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(exists(User::id), label = "user")]
    user_id: Option<i64>,
}

pub async fn store_token(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CreateToken>,
) -> laravel::Result<Redirect> {
    let owner = match form.user_id {
        Some(id) => User::find_or_fail(id).await?,
        None => user,
    };
    let plain = create_api_token(&owner, &form.name).await?;

    inertia::flash("token", plain)?;

    Ok(redirect!(index))
}

pub async fn destroy_token(personal_access_token: PersonalAccessToken) -> laravel::Result<Redirect> {
    personal_access_token.delete().await?;

    toast("Token revoked.", redirect!(index))
}
