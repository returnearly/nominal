use laravel::auth::Authenticate;
use laravel::broadcast::Channels;
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{admin, status_pages};
use crate::http::middleware::{apply_interface_auth, authenticate_subscriber, prevent_subscriber_forgery};

pub fn routes(route: &mut Router) {
    route.get("/", status_pages::home);
    route.get("/status/{slug}", status_pages::show_by_slug);
    route
        .post("/status/{slug}/unlock", status_pages::unlock_by_slug)
        .middleware(Throttle::per_minute(10).bucket("status-unlock"));
    route.get("/status/{slug}/incidents/{incident}", status_pages::incident_by_slug);
    route.get("/incidents/{incident}", status_pages::incident_on_domain);
    route
        .post("/unlock", status_pages::unlock_on_domain)
        .middleware(Throttle::per_minute(10).bucket("status-unlock"));

    route.get("/admin/login", admin::auth::login_form);
    route
        .post("/admin/login", admin::auth::login)
        .middleware(Throttle::per_minute(10).bucket("login"));

    let mut channels = Channels::default();
    super::channels::routes(&mut channels);
    route
        .post("/broadcasting/auth", channels)
        .without_middleware::<PreventRequestForgery>()
        .middleware(prevent_subscriber_forgery)
        .middleware(authenticate_subscriber);

    route.prefix("/admin").middleware(apply_interface_auth).group(|route| {
        route.post("/logout", admin::auth::logout);

        route.middleware(Authenticate).group(|route| {
            route.get("/", admin::auth::home);
            route.get("/history", admin::history::index);

            route.get("/monitors", admin::monitors::index);
            route.get("/monitors/create", admin::monitors::create);
            route.post("/monitors", admin::monitors::store);
            route.get("/monitors/{monitor}", admin::monitors::show);
            route.get("/monitors/{monitor}/edit", admin::monitors::edit);
            route.put("/monitors/{monitor}", admin::monitors::update);
            route.delete("/monitors/{monitor}", admin::monitors::destroy);
            route.post("/monitors/{monitor}/check", admin::monitors::check_now);
            route.post("/monitors/{monitor}/pause", admin::monitors::pause);
            route.post("/monitors/{monitor}/resume", admin::monitors::resume);
            route.post(
                "/monitors/{monitor}/clear-statistics",
                admin::monitors::clear_statistics,
            );
            route.post("/monitors/{monitor}/maintenance", admin::monitors::start_maintenance);
            route.delete("/monitors/{monitor}/maintenance", admin::monitors::end_maintenance);

            route.get("/status-pages", admin::status_pages::index);
            route.get("/status-pages/create", admin::status_pages::create);
            route.post("/status-pages", admin::status_pages::store);
            route.delete("/status-pages", admin::status_pages::destroy_many);
            route.get("/status-pages/{status_page}/edit", admin::status_pages::edit);
            route.put("/status-pages/{status_page}", admin::status_pages::update);
            route.delete("/status-pages/{status_page}", admin::status_pages::destroy);

            route.get("/incidents", admin::incidents::index);
            route.get("/incidents/create", admin::incidents::create);
            route.post("/incidents", admin::incidents::store);
            route.delete("/incidents", admin::incidents::destroy_many);
            route.get("/incidents/{incident}/edit", admin::incidents::edit);
            route.put("/incidents/{incident}", admin::incidents::update);
            route.delete("/incidents/{incident}", admin::incidents::destroy);

            route.get("/maintenance", admin::maintenance::index);
            route.get("/maintenance/create", admin::maintenance::create);
            route.post("/maintenance", admin::maintenance::store);
            route.get("/maintenance/{maintenance_window}/edit", admin::maintenance::edit);
            route.put("/maintenance/{maintenance_window}", admin::maintenance::update);
            route.delete("/maintenance/{maintenance_window}", admin::maintenance::destroy);
            route.post("/maintenance/{maintenance_window}/end", admin::maintenance::end);

            route.get("/scheduled-reports", admin::scheduled_reports::index);
            route.get("/scheduled-reports/create", admin::scheduled_reports::create);
            route.post("/scheduled-reports", admin::scheduled_reports::store);
            route.get(
                "/scheduled-reports/{scheduled_report}/edit",
                admin::scheduled_reports::edit,
            );
            route.put(
                "/scheduled-reports/{scheduled_report}",
                admin::scheduled_reports::update,
            );
            route.delete(
                "/scheduled-reports/{scheduled_report}",
                admin::scheduled_reports::destroy,
            );
            route.post(
                "/scheduled-reports/{scheduled_report}/send",
                admin::scheduled_reports::send_now,
            );

            route.get("/settings/channels", admin::channels::index);
            route.get("/settings/channels/create", admin::channels::create);
            route.post("/settings/channels", admin::channels::store);
            route.delete("/settings/channels", admin::channels::destroy_many);
            route.get("/settings/channels/{notification_channel}/edit", admin::channels::edit);
            route.put("/settings/channels/{notification_channel}", admin::channels::update);
            route.delete("/settings/channels/{notification_channel}", admin::channels::destroy);
            route.post("/settings/channels/{notification_channel}/test", admin::channels::test);
            route.post(
                "/settings/channels/{notification_channel}/regenerate-keys",
                admin::channels::regenerate_keys,
            );
            route.post(
                "/settings/channels/{notification_channel}/devices",
                admin::channels::subscribe,
            );
            route.delete(
                "/settings/channels/{notification_channel}/devices/{device}",
                admin::channels::unsubscribe,
            );

            route.get("/settings/probes", admin::probes::index);
            route.get("/settings/probes/create", admin::probes::create);
            route.post("/settings/probes", admin::probes::store);
            route.delete("/settings/probes", admin::probes::destroy_many);
            route.get("/settings/probes/{probe}/edit", admin::probes::edit);
            route.put("/settings/probes/{probe}", admin::probes::update);
            route.delete("/settings/probes/{probe}", admin::probes::destroy);

            route.get("/settings/users", admin::users::index);
            route.get("/settings/users/create", admin::users::create);
            route.post("/settings/users", admin::users::store);
            route.get("/settings/users/{user}/edit", admin::users::edit);
            route.put("/settings/users/{user}", admin::users::update);
            route.delete("/settings/users/{user}", admin::users::destroy);

            // Bookmarks from the PHP admin.
            route.redirect("/settings/general", "/admin/settings");
            route.redirect("/settings/api-tokens", "/admin/settings");
            route.redirect("/settings/notification-channels", "/admin/settings/channels");
            route.redirect(
                "/settings/notification-channels/{*path}",
                "/admin/settings/channels/{*path}",
            );

            route.get("/settings", admin::settings::index);
            route.post("/settings/tokens", admin::settings::store_token);
            route.delete(
                "/settings/tokens/{personal_access_token}",
                admin::settings::destroy_token,
            );
        });
    });

    route.fallback(async || laravel::abort(404));
}
