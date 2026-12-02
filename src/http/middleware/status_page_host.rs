use std::collections::BTreeSet;

use laravel::http::{Method, Next, Request, Response, middleware};
use laravel::str::Uuid;

use crate::models::StatusPage;

/// A custom domain serves only its status page: `GET /`, `GET /incidents/{incident}`, and
/// `POST /unlock`. Everything else there, the admin, API, metrics, and health check included, is
/// a 404.
#[middleware]
pub async fn restrict_status_page_host(request: Request, next: Next) -> laravel::Result<Response> {
    if is_status_page_host(&request).await? {
        laravel::abort_unless(is_status_page_request(&request), 404)?;
    }

    Ok(next.run(request).await)
}

async fn is_status_page_host(request: &Request) -> laravel::Result<bool> {
    let domains: BTreeSet<String> = hosts(request)
        .into_iter()
        .filter(|host| !StatusPage::host_matches_app(host))
        .filter_map(|host| StatusPage::normalize_domain(Some(&host)))
        .collect();

    if domains.is_empty() {
        return Ok(false);
    }

    StatusPage::query()
        .filter(StatusPage::custom_domain.is_in(domains.into_iter().collect::<Vec<_>>()))
        .exists()
        .await
}

/// The resolved host plus every `Host` and `X-Forwarded-Host` value, so a proxy can't hide a
/// custom domain behind the app's host or the reverse.
fn hosts(request: &Request) -> Vec<String> {
    let mut hosts = vec![request.host()];

    for name in ["host", "x-forwarded-host"] {
        for value in request.headers().get_all(name) {
            let Ok(value) = value.to_str() else {
                continue;
            };

            hosts.extend(
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|host| !host.is_empty())
                    .map(String::from),
            );
        }
    }

    hosts
}

fn is_status_page_request(request: &Request) -> bool {
    let path = request.path().trim_matches('/');
    let method = request.method();
    let reading = method == Method::GET || method == Method::HEAD;

    if path.is_empty() {
        return reading;
    }

    if path == "unlock" {
        return method == Method::POST;
    }

    reading
        && path
            .strip_prefix("incidents/")
            .is_some_and(|incident| !incident.contains('/') && incident.parse::<Uuid>().is_ok())
}
