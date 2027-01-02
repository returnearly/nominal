use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;

use crate::models::{PersonalAccessToken, User};

/// Authenticates `Authorization: Bearer {id}|{secret}` personal access tokens, the format
/// Sanctum issued and the Terraform provider still sends.
#[singleton]
pub struct SanctumTokens;

impl RequestGuard for SanctumTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        PersonalAccessToken::authenticate(token).await
    }
}
