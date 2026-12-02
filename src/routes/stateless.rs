use laravel::prelude::*;

use crate::http::handlers::graphql;

/// Routes for machines rather than browsers, outside the `web` group so they get no session or
/// CSRF check.
pub fn routes(route: &mut Router) {
    route.post("/graphql", graphql::store);
}
