use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::end_maintenance_window;
use crate::http::handlers::admin::require_admin;
use crate::models::{MaintenanceWindow, User};

pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    let windows = MaintenanceWindow::query()
        .order_by(MaintenanceWindow::starts_at.desc())
        .limit(100)
        .get()
        .await?;

    let mut rows = Vec::with_capacity(windows.len());

    for window in windows {
        let monitor_count = if window.applies_to_all {
            0
        } else {
            window.monitors().query().count().await? as i64
        };

        rows.push(serde_json::json!({
            "id": window.id,
            "title": window.title,
            "starts_at": window.starts_at.to_string(),
            "ends_at": window.ends_at.map(|at| at.to_string()).unwrap_or_default(),
            "applies_to_all": window.applies_to_all,
            "cancelled_at": window.cancelled_at.map(|at| at.to_string()),
            "phase": window.phase(),
            "monitor_count": monitor_count,
        }));
    }

    Ok(inertia::render("Maintenance/Index", props! { windows => rows }))
}

pub async fn end(auth: Auth<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    let Some(window) = MaintenanceWindow::query()
        .filter(MaintenanceWindow::id.eq(id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    end_maintenance_window(window).await?;

    Ok(Redirect::to("/admin/maintenance").with("status", "Maintenance ended."))
}
