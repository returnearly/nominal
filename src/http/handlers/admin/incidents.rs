use laravel::inertia::{self, Page, props};
use laravel::model::{create as insert, update as change};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use super::list::{Selection, Sort, both, deleted, search};
use super::{Choice, FormErrors, PER_PAGE, choices, toast};
use crate::actions::{IncidentInput, save_incident};
use crate::enums::{IncidentImpact, IncidentStatus};
use crate::models::{Incident, IncidentUpdate, Monitor, StatusPage};

#[derive(Serialize)]
pub struct IncidentRow {
    id: Uuid,
    title: String,
    status: IncidentStatus,
    status_label: &'static str,
    status_color: &'static str,
    impact_label: &'static str,
    impact_color: &'static str,
    status_page_name: String,
    started_at: Timestamp,
    resolved_at: Option<Timestamp>,
}

impl IncidentRow {
    /// Needs `status_page` loaded.
    pub fn new(incident: Incident) -> Self {
        Self {
            id: incident.id,
            status_page_name: incident.status_page.name.clone(),
            title: incident.title,
            status: incident.status,
            status_label: incident.status.label(),
            status_color: incident.status.color(),
            impact_label: incident.impact.label(),
            impact_color: incident.impact.color(),
            started_at: incident.started_at,
            resolved_at: incident.resolved_at,
        }
    }
}

#[laravel::query]
#[derive(Serialize)]
pub struct IncidentFilters {
    status: Option<IncidentStatus>,
    status_page_id: Option<Uuid>,
    #[validate(max_length(200))]
    q: Option<String>,
    sort: Option<String>,
    #[validate(one_of(["asc", "desc"]))]
    dir: Option<String>,
}

fn statuses() -> Vec<Choice> {
    choices(IncidentStatus::ALL, IncidentStatus::as_str, IncidentStatus::label)
}

pub async fn index(Query(filters): Query<IncidentFilters>) -> laravel::Result<Page> {
    let sort = Sort::new(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["started_at", "title"],
        ("started_at", true),
    );
    let incidents =
        Incident::query()
            .with(Incident::status_page)
            .filter(search(filters.q.as_deref()).map(|q| {
                Incident::title.contains(q) | Incident::status_page.exists_where(StatusPage::name.contains(q))
            }))
            .filter(Incident::status.eq_if_some(filters.status))
            .filter(Incident::status_page_id.eq_if_some(filters.status_page_id))
            .order_by(sort.order(match sort.column {
                "title" => both!(Incident::title),
                _ => both!(Incident::started_at),
            }))
            .order_by(sort.order(both!(Incident::id)))
            .paginate(PER_PAGE)
            .await?
            .appends(&filters)
            .map(IncidentRow::new);
    let pages: Vec<Choice> = StatusPage::query()
        .order_by(StatusPage::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|page| Choice::new(page.id, page.name))
        .collect();

    Ok(inertia::render(
        "Incidents/Index",
        props! { incidents, filters, pages, statuses => statuses() },
    ))
}

#[derive(Serialize)]
struct UpdateForm {
    id: Option<Uuid>,
    status: IncidentStatus,
    message: String,
    posted_at: Timestamp,
}

#[derive(Serialize)]
struct IncidentForm {
    id: Option<Uuid>,
    status_page_id: Option<Uuid>,
    title: String,
    status: IncidentStatus,
    impact: IncidentImpact,
    started_at: Timestamp,
    resolved_at: Option<Timestamp>,
    monitor_ids: Vec<Uuid>,
    updates: Vec<UpdateForm>,
}

#[derive(Serialize)]
struct PageChoice {
    value: Uuid,
    label: String,
    monitors: Vec<Choice>,
}

#[laravel::query]
pub struct CreateQuery {
    status_page_id: Option<Uuid>,
}

pub async fn create(Query(query): Query<CreateQuery>) -> laravel::Result<Page> {
    let now = laravel::now().timestamp();

    form_page(IncidentForm {
        id: None,
        status_page_id: query.status_page_id,
        title: String::new(),
        status: IncidentStatus::Investigating,
        impact: IncidentImpact::Minor,
        started_at: now,
        resolved_at: None,
        monitor_ids: Vec::new(),
        updates: vec![UpdateForm {
            id: None,
            status: IncidentStatus::Investigating,
            message: String::new(),
            posted_at: now,
        }],
    })
    .await
}

pub async fn edit(incident: Incident) -> laravel::Result<Page> {
    let updates = incident
        .updates()
        .order_by(IncidentUpdate::posted_at.asc())
        .order_by(IncidentUpdate::created_at.asc())
        .get()
        .await?
        .into_iter()
        .map(|update| UpdateForm {
            id: Some(update.id),
            status: update.status,
            message: update.message,
            posted_at: update.posted_at,
        })
        .collect();

    form_page(IncidentForm {
        id: Some(incident.id),
        monitor_ids: incident.monitors().query().pluck(Monitor::id).await?,
        status_page_id: Some(incident.status_page_id),
        title: incident.title,
        status: incident.status,
        impact: incident.impact,
        started_at: incident.started_at,
        resolved_at: incident.resolved_at,
        updates,
    })
    .await
}

async fn form_page(incident: IncidentForm) -> laravel::Result<Page> {
    let pages: Vec<PageChoice> = StatusPage::query()
        .with(StatusPage::monitors.query(|monitors| monitors.order_by(Monitor::name.asc())))
        .order_by(StatusPage::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|page| PageChoice {
            value: page.id,
            monitors: page
                .monitors
                .iter()
                .map(|monitor| Choice::new(monitor.id, monitor.name.clone()))
                .collect(),
            label: page.name,
        })
        .collect();

    Ok(inertia::render(
        "Incidents/Form",
        props! {
            incident,
            pages,
            statuses => statuses(),
            impacts => choices(IncidentImpact::ALL, IncidentImpact::as_str, IncidentImpact::label),
        },
    ))
}

#[laravel::input]
pub struct UpdateInput {
    id: Option<Uuid>,
    #[validate(required)]
    status: IncidentStatus,
    #[validate(required)]
    message: String,
    #[validate(required, label = "posted time")]
    posted_at: Timestamp,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreIncident {
    #[validate(required, exists(StatusPage::id), label = "status page")]
    status_page_id: Uuid,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required)]
    status: IncidentStatus,
    #[validate(required)]
    impact: IncidentImpact,
    #[validate(required, label = "start time")]
    started_at: Timestamp,
    resolved_at: Option<Timestamp>,
    #[serde(default)]
    monitor_ids: Vec<Uuid>,
    #[serde(default)]
    updates: Vec<UpdateInput>,
}

impl StoreIncident {
    async fn save(self, incident: Option<Incident>) -> laravel::Result<()> {
        let page = StatusPage::find_or_fail(self.status_page_id).await?;
        let monitor_ids = page
            .monitors()
            .query()
            .filter(Monitor::id.is_in(self.monitor_ids))
            .pluck(Monitor::id)
            .await?;
        let input = IncidentInput {
            status_page_id: Some(self.status_page_id),
            title: Some(self.title),
            status: Some(self.status),
            impact: Some(self.impact),
            message: None,
            started_at: Some(self.started_at),
            resolved_at: Some(self.resolved_at),
            monitor_ids: Some(monitor_ids),
        };
        let updates = self.updates;

        laravel::db::transaction(async |_| {
            let incident = save_incident(input, incident).await.for_form()?;
            let mut existing = incident.updates().get().await?;

            for update in updates {
                let found = existing.iter().position(|row| Some(row.id) == update.id);

                if let Some(index) = found {
                    let mut row = existing.swap_remove(index);
                    change!(row {
                        status: update.status,
                        message: update.message,
                        posted_at: update.posted_at,
                    })
                    .await?;
                } else {
                    insert!(IncidentUpdate {
                        incident_id: incident.id,
                        status: update.status,
                        message: update.message,
                        posted_at: update.posted_at,
                    })
                    .await?;
                }
            }

            for row in existing {
                row.delete().await?;
            }

            Ok(())
        })
        .await
    }
}

pub async fn store(Valid(form): Valid<StoreIncident>) -> laravel::Result<Redirect> {
    form.save(None).await?;

    toast("Incident created.", redirect!(index))
}

pub async fn update(incident: Incident, Valid(form): Valid<StoreIncident>) -> laravel::Result<Redirect> {
    form.save(Some(incident)).await?;

    toast("Incident saved.", redirect!(index))
}

pub async fn destroy(incident: Incident) -> laravel::Result<Redirect> {
    incident.delete().await?;

    toast("Incident deleted.", redirect!(index))
}

pub async fn destroy_many(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
    let count = Incident::query()
        .filter(Incident::id.is_in(selection.ids))
        .delete()
        .await?;

    deleted(count, "incident", "incidents")
}
