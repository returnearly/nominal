use laravel::hash;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::{
    IncidentView, PageView, StatusPageSnapshot, public_status_page_by_host, public_status_page_by_slug,
};
use crate::models::{Incident, StatusPage};

/// `GET /`: a custom domain's status page, or the admin on the app's own host.
pub async fn home(request: Request) -> laravel::Result<Response> {
    match public_status_page_by_host(&request.host()).await? {
        Some(page) => show(&request, &page, true).await,
        None => Ok(Redirect::to("/admin").into_response()),
    }
}

/// `GET /status/{slug}`
pub async fn show_by_slug(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    show(&request, &published_by_slug(&slug).await?, false).await
}

/// `GET /status/{slug}/incidents/{incident}`
pub async fn incident_by_slug(
    Params((slug, incident)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    incident_page(&request, &published_by_slug(&slug).await?, &incident, false).await
}

/// `POST /status/{slug}/unlock`
pub async fn unlock_by_slug(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let page = published_by_slug(&slug).await?;

    unlock(&request, &page, &format!("/status/{slug}")).await
}

/// `GET /incidents/{incident}` on a custom domain.
pub async fn incident_on_domain(Params(incident): Params<String>, request: Request) -> laravel::Result<Response> {
    incident_page(&request, &published_by_host(&request).await?, &incident, true).await
}

/// `POST /unlock` on a custom domain.
pub async fn unlock_on_domain(request: Request) -> laravel::Result<Response> {
    let page = published_by_host(&request).await?;

    unlock(&request, &page, "/").await
}

#[derive(Serialize)]
struct ShowData {
    #[serde(flatten)]
    snapshot: StatusPageSnapshot,
    disable_refresh: bool,
}

#[derive(Serialize)]
struct IncidentData {
    page: PageView,
    incident: IncidentView,
    disable_refresh: bool,
}

#[derive(Serialize)]
struct PasswordData {
    page: PageView,
    error: Option<&'static str>,
    unlock_action: String,
    disable_refresh: bool,
}

#[laravel::input]
struct UnlockInput {
    password: Option<String>,
}

async fn show(request: &Request, page: &StatusPage, on_custom_domain: bool) -> laravel::Result<Response> {
    if let Some(gate) = password_gate(request, page, on_custom_domain)? {
        return Ok(gate.into_response());
    }

    let snapshot = StatusPageSnapshot::build(page, on_custom_domain).await?;

    Ok(view(
        "status.show",
        ShowData {
            snapshot,
            disable_refresh: false,
        },
    )
    .into_response())
}

async fn incident_page(
    request: &Request,
    page: &StatusPage,
    incident: &str,
    on_custom_domain: bool,
) -> laravel::Result<Response> {
    if let Some(gate) = password_gate(request, page, on_custom_domain)? {
        return Ok(gate.into_response());
    }

    let id = incident.parse::<Uuid>().map_err(|_| laravel::abort(404))?;
    let incident = Incident::query()
        .filter(Incident::id.eq(id) & Incident::status_page_id.eq(page.id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(view(
        "status.incident",
        IncidentData {
            page: PageView::new(page, on_custom_domain),
            incident: IncidentView::build(&incident).await?,
            disable_refresh: false,
        },
    )
    .into_response())
}

async fn unlock(request: &Request, page: &StatusPage, redirect_to: &str) -> laravel::Result<Response> {
    let Some(hashed) = page.password.as_ref() else {
        return Err(laravel::abort(404));
    };

    let input: UnlockInput = request.parse()?;
    let valid = hash::check(input.password.as_deref().unwrap_or_default(), hashed).await;

    if !valid {
        return Ok(view(
            "status.password",
            PasswordData {
                page: PageView::new(page, false),
                error: Some("That password is incorrect."),
                unlock_action: request.url(),
                disable_refresh: true,
            },
        )
        .with_status(422)
        .into_response());
    }

    request.session()?.put(&page.password_session_key(), true);

    Ok(Redirect::to(redirect_to).into_response())
}

fn password_gate(request: &Request, page: &StatusPage, on_custom_domain: bool) -> laravel::Result<Option<View>> {
    if !page.is_password_protected() {
        return Ok(None);
    }

    if request.session()?.get::<bool>(&page.password_session_key()) == Some(true) {
        return Ok(None);
    }

    let unlock_action = if on_custom_domain {
        laravel::url::to("/unlock")
    } else {
        laravel::url::to(&format!("{}/unlock", page.path()))
    };

    Ok(Some(view(
        "status.password",
        PasswordData {
            page: PageView::new(page, on_custom_domain),
            error: None,
            unlock_action,
            disable_refresh: true,
        },
    )))
}

async fn published_by_slug(slug: &str) -> laravel::Result<StatusPage> {
    public_status_page_by_slug(slug)
        .await?
        .ok_or_else(|| laravel::abort(404))
}

async fn published_by_host(request: &Request) -> laravel::Result<StatusPage> {
    public_status_page_by_host(&request.host())
        .await?
        .ok_or_else(|| laravel::abort(404))
}
