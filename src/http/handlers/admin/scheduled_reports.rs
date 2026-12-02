use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::send_scheduled_report;
use crate::http::handlers::admin::require_admin;
use crate::models::{ScheduledReport, User};

pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let _user = require_admin(&auth).await?;
    let reports = ScheduledReport::query()
        .order_by(ScheduledReport::name.asc())
        .get()
        .await?;

    let rows: Vec<_> = reports
        .into_iter()
        .map(|report| {
            serde_json::json!({
                "id": report.id,
                "name": report.name,
                "cadence": report.cadence.as_str(),
                "scope": report.scope.as_str(),
                "enabled": report.enabled,
                "next_run_at": report.next_run_at.map(|at| at.to_string()),
                "last_sent_at": report.last_sent_at.map(|at| at.to_string()),
                "last_error": report.last_error,
            })
        })
        .collect();

    Ok(inertia::render("ScheduledReports/Index", props! { reports => rows }))
}

pub async fn send_now(auth: Auth<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    let _user = require_admin(&auth).await?;
    let Some(mut report) = ScheduledReport::query()
        .filter(ScheduledReport::id.eq(id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    send_scheduled_report(&mut report, true).await?;

    Ok(Redirect::to("/admin/scheduled-reports").with("status", "Report sent."))
}
