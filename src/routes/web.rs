use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::{admin, status_pages};
use crate::http::middleware::apply_interface_auth;

pub fn routes(route: &mut Router) {
    route.get("/", status_pages::home);
    route.get("/status/{slug}", status_pages::show_by_slug);
    route.post("/status/{slug}/unlock", status_pages::unlock_by_slug);
    route.get("/status/{slug}/incidents/{incident}", status_pages::incident_by_slug);
    route.get("/incidents/{incident}", status_pages::incident_on_domain);
    route.post("/unlock", status_pages::unlock_on_domain);

    route.get("/admin/login", admin::auth::login_form);
    route.post("/admin/login", admin::auth::login);

    route
        .prefix("/admin")
        .middleware(apply_interface_auth)
        .group(|route| {
            route.post("/logout", admin::auth::logout);

            route
                .middleware(Authenticate)
                .group(|route| {
                    route.get("/", admin::auth::monitors_home);
                    route.get("/monitors", admin::monitors::index);
                    route.get("/monitors/create", admin::monitors::create);
                    route.post("/monitors", admin::monitors::store);
                    route.get("/monitors/{monitor}", admin::monitors::show);
                    route.get("/monitors/{monitor}/edit", admin::monitors::edit);
                    route.put("/monitors/{monitor}", admin::monitors::update);
                    route.patch("/monitors/{monitor}", admin::monitors::update);
                    route.post("/monitors/{monitor}/check", admin::monitors::check_now);
                    route.post("/monitors/{monitor}/pause", admin::monitors::pause);
                    route.post("/monitors/{monitor}/resume", admin::monitors::resume);

                    route.get("/history", admin::history::index);
                    route.get("/status-pages", admin::status_pages::index);
                    route.get("/incidents", admin::incidents::index);
                    route.get("/maintenance", admin::maintenance::index);
                    route.post("/maintenance/{id}/end", admin::maintenance::end);
                    route.get("/scheduled-reports", admin::scheduled_reports::index);
                    route.post("/scheduled-reports/{id}/send", admin::scheduled_reports::send_now);
                    route.get("/settings", admin::settings::index);
                    route.post("/settings/tokens", admin::settings::store_token);
                    route.delete("/settings/tokens/{id}", admin::settings::destroy_token);
                });
        });

    route.fallback(async || laravel::abort(404));
}
