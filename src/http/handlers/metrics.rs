use laravel::prelude::*;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::config::Nominal;
use crate::metrics;
use crate::models::User;

/// `GET /metrics`: Prometheus text exposition of the cached check series. Callers send
/// `NOMINAL_METRICS_TOKEN` or an API token unless `NOMINAL_METRICS_PUBLIC` is on.
pub async fn show(user: Option<Authenticated<User>>, request: Request) -> laravel::Result<Response> {
    let config = laravel::config();
    let config = config.section::<Nominal>();

    if !config.metrics_public && user.is_none() && !has_metrics_token(config, request.bearer_token()) {
        return Ok("Unauthorized"
            .with_status(401)
            .with_header("www-authenticate", "Bearer"));
    }

    Ok(metrics::render_prometheus()
        .await?
        .with_header("content-type", "text/plain; version=0.0.4; charset=utf-8"))
}

fn has_metrics_token(config: &Nominal, given: Option<&str>) -> bool {
    let expected = config.metrics_token.as_deref().map(str::trim).unwrap_or_default();
    let Some(given) = given.filter(|_| !expected.is_empty()) else {
        return false;
    };

    Sha256::digest(expected.as_bytes())
        .ct_eq(&Sha256::digest(given.as_bytes()))
        .into()
}
