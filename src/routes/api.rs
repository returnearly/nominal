use laravel::http::Method;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::heartbeats;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.on(
        &[Method::GET, Method::POST],
        "/heartbeat/{token}/{signal?}",
        heartbeats::store,
    );
}
