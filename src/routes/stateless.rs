use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::guards::SanctumTokens;
use crate::http::handlers::{badges, graphql, metrics};

/// Routes for machines rather than browsers, outside the `web` group so they get no session or
/// CSRF check.
pub fn routes(route: &mut Router) {
    route
        .post("/graphql", graphql::store)
        .middleware(Authenticate::via::<SanctumTokens>().optional());
    route
        .get("/metrics", metrics::show)
        .middleware(Authenticate::via::<SanctumTokens>().optional());

    route.prefix("/embed/badges/{monitor}").group(|route| {
        route.get("/status.svg", badges::status_svg);
        route.get("/status.json", badges::status_json);

        route.get("/{kind}/{period}/badge.svg", badges::windowed_svg);
        route.get("/{kind}/{period}/badge.json", badges::windowed_json);
        route.get("/{kind}/{period}", badges::windowed_json);

        route.get("/{kind}/badge.svg", badges::default_svg);
        route.get("/{kind}/badge.json", badges::default_json);
        route.get("/{kind}", badges::default_json);
    });
}
