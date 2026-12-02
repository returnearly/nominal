use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::http::handlers::admin::require_admin;
use crate::models::{StatusPage, StatusPageMonitor, User};

pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    let pages = StatusPage::query().order_by(StatusPage::name.asc()).get().await?;

    let mut rows = Vec::with_capacity(pages.len());
    for page in pages {
        let monitor_count = StatusPageMonitor::query()
            .filter(StatusPageMonitor::status_page_id.eq(page.id))
            .count()
            .await?;
        rows.push(serde_json::json!({
            "id": page.id,
            "name": page.name,
            "slug": page.slug,
            "published": page.published,
            "custom_domain": page.custom_domain,
            "monitor_count": monitor_count,
            "updated_at": page.updated_at.to_string(),
        }));
    }

    Ok(inertia::render("StatusPages/Index", props! { pages => rows }))
}
