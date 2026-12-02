use laravel::prelude::*;

use crate::http::handlers::status_pages;

pub fn routes(route: &mut Router) {
    route.get("/", status_pages::home);
    route.get("/status/{slug}", status_pages::show_by_slug);
    route.post("/status/{slug}/unlock", status_pages::unlock_by_slug);
    route.get("/status/{slug}/incidents/{incident}", status_pages::incident_by_slug);
    route.get("/incidents/{incident}", status_pages::incident_on_domain);
    route.post("/unlock", status_pages::unlock_on_domain);

    route.fallback(async || laravel::abort(404));
}
