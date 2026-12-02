use laravel::prelude::*;

use crate::metrics;

/// `GET /metrics`: Prometheus text exposition of the cached check series.
pub async fn show() -> laravel::Result<Response> {
    Ok(metrics::render_prometheus()
        .await?
        .with_header("content-type", "text/plain; version=0.0.4; charset=utf-8"))
}
