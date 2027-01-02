use laravel::http::Method;
use laravel::prelude::*;

use crate::http::handlers::heartbeats;

pub fn routes(route: &mut Router) {
    route.on(
        &[Method::GET, Method::POST],
        "/heartbeat/{token}/{signal?}",
        heartbeats::store,
    );
}
