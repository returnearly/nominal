use std::time::Duration;

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use laravel::cache;
use laravel::http::client;
use serde::{Deserialize, Serialize};

use crate::config::CloudflareAccess;

const REFRESH_COOLDOWN: Duration = Duration::from_secs(30);
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Deserialize)]
pub struct AccessClaims {
    pub email: Option<String>,
    pub sub: Option<String>,
    pub name: Option<String>,
    pub exp: i64,
}

impl AccessClaims {
    /// Service tokens carry a `common_name` and an empty subject, and never sign in to the admin.
    pub fn user_email(&self) -> Option<&str> {
        self.sub.as_deref().filter(|sub| !sub.trim().is_empty())?;

        self.email.as_deref().map(str::trim).filter(|email| email.contains('@'))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Jwk {
    kid: String,
    n: String,
    e: String,
    kty: String,
}

impl Jwks {
    fn key(&self, kid: &str) -> Option<&Jwk> {
        self.keys.iter().find(|key| key.kid == kid && key.kty == "RSA")
    }
}

/// Validates a Cloudflare Access JWT against the team's JWKS and audience.
pub async fn validate_access_token(
    token: &str,
    config: &CloudflareAccess,
    audience: &str,
) -> laravel::Result<AccessClaims> {
    let header = decode_header(token).map_err(|_| laravel::abort(401))?;
    laravel::abort_unless(header.alg == Algorithm::RS256, 401)?;
    let kid = header.kid.ok_or_else(|| laravel::abort(401))?;
    let jwk = signing_key(config, &kid).await?;
    let key = DecodingKey::from_rsa_components(&jwk.n, &jwk.e).map_err(|_| laravel::abort(401))?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.leeway = config.clock_leeway;
    validation.validate_nbf = true;
    validation.set_required_spec_claims(&["exp", "iss", "aud"]);
    validation.set_issuer(&[config.issuer()]);
    validation.set_audience(&[audience]);

    let claims = decode::<AccessClaims>(token, &key, &validation)
        .map_err(|_| laravel::abort(401))?
        .claims;

    let leeway = i64::try_from(config.clock_leeway).unwrap_or(i64::MAX);
    laravel::abort_unless(
        claims.exp.saturating_add(leeway) >= laravel::now().timestamp().as_second(),
        401,
    )?;

    Ok(claims)
}

async fn signing_key(config: &CloudflareAccess, kid: &str) -> laravel::Result<Jwk> {
    let url = config.certs_url();
    let cache_key = format!("cloudflare:jwks:{url}");

    if let Some(cached) = cache::get::<Jwks>(&cache_key).await? {
        if let Some(key) = cached.key(kid) {
            return Ok(key.clone());
        }

        // Cloudflare rotates keys, but forged key IDs mustn't trigger a fetch per request...
        laravel::abort_unless(
            cache::add(&format!("{cache_key}:refresh"), true, REFRESH_COOLDOWN).await?,
            401,
        )?;
    }

    let jwks: Jwks = client::get(&url)
        .timeout(FETCH_TIMEOUT)
        .ensure_successful()
        .await
        .and_then(|response| response.json())
        .map_err(|error| {
            laravel::report(error);
            laravel::abort(401)
        })?;

    cache::put(&cache_key, &jwks, Duration::from_secs(config.jwks_cache_ttl.max(60))).await?;

    jwks.key(kid).cloned().ok_or_else(|| laravel::abort(401))
}
