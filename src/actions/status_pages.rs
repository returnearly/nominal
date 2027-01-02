use laravel::hash::PasswordHash;
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;

use crate::actions::model_not_found;
use crate::enums::{IncidentImpact, IncidentStatus, StatusPageTheme};
use crate::models::{Incident, IncidentUpdate, Monitor, StatusPage, StatusPageMonitor};

/// A monitor to list on a status page, optionally under another name.
#[derive(Debug, Clone)]
pub struct StatusPageListingInput {
    pub monitor_id: Uuid,
    pub public_name: Option<String>,
}

/// The fields to change on a status page. `None` keeps the current value, and a blank optional
/// text field clears it.
#[derive(Debug, Clone, Default)]
pub struct StatusPageInput {
    pub name: Option<String>,
    pub slug: Option<String>,
    /// `Some(None)` removes the custom domain.
    pub custom_domain: Option<Option<String>>,
    pub headline: Option<String>,
    pub description: Option<String>,
    pub logo_url: Option<String>,
    pub favicon_url: Option<String>,
    pub footer_text: Option<String>,
    pub custom_css: Option<String>,
    pub theme: Option<StatusPageTheme>,
    pub published: Option<bool>,
    pub show_targets: Option<bool>,
    pub show_check_details: Option<bool>,
    pub show_tags: Option<bool>,
    pub show_maintenance_details: Option<bool>,
    /// `Some(None)` or an empty password removes the password.
    pub password: Option<Option<String>>,
    pub refresh_seconds: Option<i32>,
    /// Replaces the listed monitors, in order.
    pub listings: Option<Vec<StatusPageListingInput>>,
}

pub async fn save_status_page(input: StatusPageInput, page: Option<StatusPage>) -> laravel::Result<StatusPage> {
    let existing = page.as_ref();
    let keep = |value: Option<String>, current: Option<&Option<String>>| match value {
        Some(value) => Some(value).filter(|value| !value.trim().is_empty()),
        None => current.cloned().flatten(),
    };

    let Some(name) = input.name.or(existing.map(|page| page.name.clone())) else {
        return Err(InvalidInput::new().with("name", "The name field is required.").into());
    };
    let Some(slug) = input.slug.or(existing.map(|page| page.slug.clone())) else {
        return Err(InvalidInput::new().with("slug", "The slug field is required.").into());
    };

    let custom_domain = match input.custom_domain {
        Some(domain) => StatusPage::normalize_domain(domain.as_deref()),
        None => existing.and_then(|page| page.custom_domain.clone()),
    };
    let headline = keep(input.headline, existing.map(|page| &page.headline));
    let description = keep(input.description, existing.map(|page| &page.description));
    let logo_url = keep(input.logo_url, existing.map(|page| &page.logo_url));
    let favicon_url = keep(input.favicon_url, existing.map(|page| &page.favicon_url));
    let footer_text = keep(input.footer_text, existing.map(|page| &page.footer_text));
    let custom_css = keep(input.custom_css, existing.map(|page| &page.custom_css));
    let theme = input
        .theme
        .or(existing.map(|page| page.theme))
        .unwrap_or(StatusPageTheme::Dark);
    let published = input.published.or(existing.map(|page| page.published)).unwrap_or(false);
    let show_targets = input
        .show_targets
        .or(existing.map(|page| page.show_targets))
        .unwrap_or(false);
    let show_check_details = input
        .show_check_details
        .or(existing.map(|page| page.show_check_details))
        .unwrap_or(false);
    let show_tags = input.show_tags.or(existing.map(|page| page.show_tags)).unwrap_or(false);
    let show_maintenance_details = input
        .show_maintenance_details
        .or(existing.map(|page| page.show_maintenance_details))
        .unwrap_or(false);
    let refresh_seconds = input
        .refresh_seconds
        .or(existing.map(|page| page.refresh_seconds))
        .unwrap_or(30);
    let password = input
        .password
        .map(|password| password.filter(|password| !password.trim().is_empty()));

    let mut page = match page {
        Some(mut page) => {
            update!(page {
                name,
                slug,
                custom_domain,
                headline,
                description,
                logo_url,
                favicon_url,
                footer_text,
                custom_css,
                theme,
                published,
                show_targets,
                show_check_details,
                show_tags,
                show_maintenance_details,
                refresh_seconds,
            })
            .await?;

            page
        }
        None => {
            create!(StatusPage {
                name,
                slug,
                custom_domain,
                headline,
                description,
                logo_url,
                favicon_url,
                footer_text,
                custom_css,
                theme,
                published,
                show_targets,
                show_check_details,
                show_tags,
                show_maintenance_details,
                refresh_seconds,
            })
            .await?
        }
    };

    match password {
        Some(Some(password)) => update!(page { password }).await?,
        Some(None) => {
            update!(page {
                password: None::<PasswordHash>
            })
            .await?
        }
        None => {}
    }

    if let Some(listings) = input.listings {
        StatusPageMonitor::query()
            .filter(StatusPageMonitor::status_page_id.eq(page.id))
            .delete()
            .await?;

        for (sort, listing) in listings.into_iter().enumerate() {
            create!(StatusPageMonitor {
                status_page_id: page.id,
                monitor_id: listing.monitor_id,
                public_name: listing.public_name,
                sort: i32::try_from(sort).unwrap_or(i32::MAX),
            })
            .await?;
        }
    }

    Ok(page)
}

/// The fields to change on an incident. `None` keeps the current value.
#[derive(Debug, Clone, Default)]
pub struct IncidentInput {
    pub status_page_id: Option<Uuid>,
    pub title: Option<String>,
    pub status: Option<IncidentStatus>,
    pub impact: Option<IncidentImpact>,
    /// The first update's message, posted only when the incident is created.
    pub message: Option<String>,
    pub started_at: Option<Timestamp>,
    /// `Some(None)` clears the resolution time of an unresolved incident.
    pub resolved_at: Option<Option<Timestamp>>,
    pub monitor_ids: Option<Vec<Uuid>>,
}

/// Opens an incident on a status page, or updates `incident`. Resolving one stamps when it was
/// resolved, and a new incident's message becomes its first update.
pub async fn save_incident(input: IncidentInput, incident: Option<Incident>) -> laravel::Result<Incident> {
    let existing = incident.as_ref();
    let status = input
        .status
        .or(existing.map(|incident| incident.status))
        .unwrap_or(IncidentStatus::Investigating);
    let impact = input
        .impact
        .or(existing.map(|incident| incident.impact))
        .unwrap_or(IncidentImpact::Minor);
    let now = laravel::now().timestamp();
    let started_at = input
        .started_at
        .or(existing.map(|incident| incident.started_at))
        .unwrap_or(now);
    let resolved_at = if status.is_resolved() {
        input
            .resolved_at
            .flatten()
            .or(existing.and_then(|incident| incident.resolved_at))
            .or(Some(now))
    } else {
        input.resolved_at.flatten()
    };

    let Some(title) = input.title.or(existing.map(|incident| incident.title.clone())) else {
        return Err(InvalidInput::new().with("title", "The title field is required.").into());
    };

    let mut incident = match incident {
        Some(mut incident) => {
            let status_page_id = input.status_page_id.unwrap_or(incident.status_page_id);

            if status_page_id != incident.status_page_id && StatusPage::find(status_page_id).await?.is_none() {
                return Err(model_not_found("StatusPage", status_page_id));
            }

            update!(incident {
                status_page_id,
                title,
                status,
                impact,
                started_at,
                resolved_at,
            })
            .await?;

            incident
        }
        None => {
            let Some(status_page_id) = input.status_page_id else {
                return Err(InvalidInput::new()
                    .with("statusPageId", "A status page is required.")
                    .into());
            };

            if StatusPage::find(status_page_id).await?.is_none() {
                return Err(model_not_found("StatusPage", status_page_id));
            }

            let incident = create!(Incident {
                status_page_id,
                title,
                status,
                impact,
                started_at,
                resolved_at,
            })
            .await?;

            if let Some(message) = input
                .message
                .as_deref()
                .map(str::trim)
                .filter(|message| !message.is_empty())
            {
                create!(IncidentUpdate {
                    incident_id: incident.id,
                    status,
                    message,
                    posted_at: started_at,
                })
                .await?;
            }

            incident
        }
    };

    if let Some(monitor_ids) = input.monitor_ids {
        sync_incident_monitors(&mut incident, monitor_ids).await?;
    }

    Ok(incident)
}

async fn sync_incident_monitors(incident: &mut Incident, monitor_ids: Vec<Uuid>) -> laravel::Result<()> {
    let known = Monitor::query()
        .filter(Monitor::id.is_in(monitor_ids.clone()))
        .pluck(Monitor::id)
        .await?;

    if let Some(missing) = monitor_ids.iter().find(|id| !known.contains(id)) {
        return Err(model_not_found("Monitor", missing));
    }

    incident.monitors().sync(monitor_ids).await?;

    Ok(())
}

/// A status update to post on an incident.
#[derive(Debug, Clone, Default)]
pub struct IncidentUpdateInput {
    pub status: Option<IncidentStatus>,
    pub message: String,
    pub posted_at: Option<Timestamp>,
}

/// Posts an update and moves the incident to its status, resolving or reopening it.
pub async fn add_incident_update(
    incident: &mut Incident,
    input: IncidentUpdateInput,
) -> laravel::Result<IncidentUpdate> {
    let status = input.status.unwrap_or(incident.status);
    let now = laravel::now().timestamp();

    let update = create!(IncidentUpdate {
        incident_id: incident.id,
        status,
        message: input.message.trim(),
        posted_at: input.posted_at.unwrap_or(now),
    })
    .await?;

    let resolved_at = if status.is_resolved() {
        incident.resolved_at.or(Some(now))
    } else {
        None
    };

    update!(incident { status, resolved_at }).await?;

    Ok(update)
}
