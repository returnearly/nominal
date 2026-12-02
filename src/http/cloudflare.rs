use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use once_cell::sync::Lazy;
use serde::Deserialize;

use crate::config::CloudflareAccess;

#[derive(Debug, Clone, Deserialize)]
pub struct AccessClaims {
    pub email: Option<String>,
    pub common_name: Option<String>,
    pub name: Option<String>,
    pub aud: Aud,
    pub exp: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Aud {
    One(String),
    Many(Vec<String>),
}

impl Aud {
    fn contains(&self, audience: &str) -> bool {
        match self {
            Self::One(value) => value == audience,
            Self::Many(values) => values.iter().any(|value| value == audience),
        }
    }
}

#[derive(Debug, Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Debug, Deserialize)]
struct Jwk {
    kid: String,
    n: String,
    e: String,
    kty: String,
}

struct CachedJwks {
    fetched_at: Instant,
    body: String,
}

static JWKS_CACHE: Lazy<Mutex<Option<CachedJwks>>> = Lazy::new(|| Mutex::new(None));

/// Validates a Cloudflare Access JWT against the team's JWKS and audience.
pub async fn validate_access_token(
    token: &str,
    config: &CloudflareAccess,
    audience: &str,
) -> laravel::Result<AccessClaims> {
    let header = decode_header(token).map_err(|_| laravel::abort(401))?;
    let kid = header.kid.ok_or_else(|| laravel::abort(401))?;
    let jwks = fetch_jwks(config).await?;
    let jwk = jwks
        .keys
        .iter()
        .find(|key| key.kid == kid && key.kty == "RSA")
        .ok_or_else(|| laravel::abort(401))?;
    let key = DecodingKey::from_rsa_components(&jwk.n, &jwk.e).map_err(|_| laravel::abort(401))?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.leeway = config.clock_leeway;
    validation.set_issuer(&[config.issuer()]);
    validation.validate_aud = false;

    let data = decode::<AccessClaims>(token, &key, &validation).map_err(|_| laravel::abort(401))?;
    laravel::abort_unless(data.claims.aud.contains(audience), 401)?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    laravel::abort_unless(data.claims.exp + config.clock_leeway >= now, 401)?;

    Ok(data.claims)
}

async fn fetch_jwks(config: &CloudflareAccess) -> laravel::Result<Jwks> {
    let ttl = Duration::from_secs(config.jwks_cache_ttl.max(60));

    if let Ok(guard) = JWKS_CACHE.lock() {
        if let Some(cache) = guard.as_ref() {
            if cache.fetched_at.elapsed() < ttl {
                return serde_json::from_str(&cache.body).map_err(|_| laravel::abort(401));
            }
        }
    }

    let response = laravel::http::client::get(config.certs_url())
        .send()
        .await
        .map_err(|_| laravel::abort(401))?;
    let body = response.text().into_owned();
    let parsed: Jwks = serde_json::from_str(&body).map_err(|_| laravel::abort(401))?;

    if let Ok(mut guard) = JWKS_CACHE.lock() {
        *guard = Some(CachedJwks {
            fetched_at: Instant::now(),
            body,
        });
    }

    Ok(parsed)
}
