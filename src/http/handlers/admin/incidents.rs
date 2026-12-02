use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::http::handlers::admin::require_admin;
use crate::models::{Incident, StatusPage, User};

pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    let incidents = Incident::query()
        .order_by(Incident::started_at.desc())
        .limit(100)
        .get()
        .await?;

    let mut rows = Vec::with_capacity(incidents.len());
    for incident in incidents {
        let page_name = StatusPage::query()
            .filter(StatusPage::id.eq(incident.status_page_id))
            .first()
            .await?
            .map(|page| page.name)
            .unwrap_or_else(|| "Unknown".into());

        rows.push(serde_json::json!({
            "id": incident.id,
            "title": incident.title,
            "status": incident.status.as_str(),
            "impact": incident.impact.as_str(),
            "status_page_name": page_name,
            "started_at": incident.started_at.to_string(),
            "resolved_at": incident.resolved_at.map(|at| at.to_string()),
        }));
    }

    Ok(inertia::render("Incidents/Index", props! { incidents => rows }))
}
