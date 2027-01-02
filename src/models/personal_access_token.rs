use laravel::model::{model, update};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::models::User;

/// A Sanctum personal access token, stored as the SHA-256 of its secret half...
#[model]
pub struct PersonalAccessToken {
    pub id: i64,
    pub tokenable_type: String,
    pub tokenable_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token: String,
    pub abilities: Option<String>,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PersonalAccessToken {
    /// The morph type the PHP app stored for users, which Sanctum matches tokens against.
    pub const USER_TYPE: &str = "App\\Models\\User";

    pub fn hash(plain: &str) -> String {
        hex::encode(Sha256::digest(plain.as_bytes()))
    }

    /// Finds a token the way Sanctum does: `{id}|{secret}` looks up the ID and compares the
    /// secret's hash, while a bare secret is looked up by its hash.
    pub async fn find_token(token: &str) -> laravel::Result<Option<Self>> {
        let Some((id, secret)) = token.split_once('|') else {
            return Self::first_where(Self::token.eq(Self::hash(token))).await;
        };

        let Ok(id) = id.parse::<i64>() else {
            return Ok(None);
        };

        let Some(found) = Self::find(id).await? else {
            return Ok(None);
        };

        let matches: bool = found.token.as_bytes().ct_eq(Self::hash(secret).as_bytes()).into();

        Ok(matches.then_some(found))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    }

    /// The user a valid, unexpired token belongs to, marking the token as just used.
    pub async fn authenticate(token: &str) -> laravel::Result<Option<User>> {
        let Some(mut token) = Self::find_token(token).await? else {
            return Ok(None);
        };

        if token.is_expired() || token.tokenable_type != Self::USER_TYPE {
            return Ok(None);
        }

        let Some(user) = User::find(token.tokenable_id).await? else {
            return Ok(None);
        };

        update!(token {
            last_used_at: laravel::now()
        })
        .await?;

        Ok(Some(user))
    }
}
