use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use super::list::{ListQuery, both};
use super::{FormErrors, PER_PAGE, known_monitors, monitor_choices, toast};
use crate::actions::{MaintenanceWindowInput, end_maintenance_window, save_maintenance_window};
use crate::models::{MaintenanceWindow, Monitor};

#[derive(Serialize)]
struct WindowRow {
    id: Uuid,
    title: String,
    message: Option<String>,
    starts_at: Timestamp,
    ends_at: Option<Timestamp>,
    applies_to_all: bool,
    phase: &'static str,
    editable: bool,
    monitor_count: u64,
}

fn editable(window: &MaintenanceWindow) -> bool {
    matches!(window.phase(), "active" | "scheduled")
}

pub async fn index(Query(filters): Query<ListQuery>) -> laravel::Result<Page> {
    let sort = filters.sort(&["starts_at", "title"], ("starts_at", true));

    let windows = MaintenanceWindow::query()
        .with_count(MaintenanceWindow::monitors)
        .filter(filters.search().map(|q| MaintenanceWindow::title.contains(q)))
        .order_by(sort.order(match sort.column {
            "title" => both!(MaintenanceWindow::title),
            _ => both!(MaintenanceWindow::starts_at),
        }))
        .order_by(sort.order(both!(MaintenanceWindow::id)))
        .paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(|window| WindowRow {
            id: window.id,
            phase: window.phase(),
            editable: editable(&window),
            monitor_count: window.monitors.count(),
            title: window.title,
            message: window.message,
            starts_at: window.starts_at,
            ends_at: window.ends_at,
            applies_to_all: window.applies_to_all,
        });

    Ok(inertia::render("Maintenance/Index", props! { windows, filters }))
}

#[derive(Serialize)]
struct WindowForm {
    id: Option<Uuid>,
    title: String,
    message: Option<String>,
    starts_at: Timestamp,
    ends_at: Option<Timestamp>,
    applies_to_all: bool,
    monitor_ids: Vec<Uuid>,
    phase: Option<&'static str>,
}

pub async fn create() -> laravel::Result<Page> {
    form_page(WindowForm {
        id: None,
        title: "Maintenance".into(),
        message: None,
        starts_at: laravel::now().timestamp(),
        ends_at: None,
        applies_to_all: false,
        monitor_ids: Vec::new(),
        phase: None,
    })
    .await
}

pub async fn edit(maintenance_window: MaintenanceWindow) -> laravel::Result<Page> {
    let window = maintenance_window;
    laravel::abort_unless(editable(&window), 403)?;

    form_page(WindowForm {
        id: Some(window.id),
        monitor_ids: window.monitors().query().pluck(Monitor::id).await?,
        phase: Some(window.phase()),
        title: window.title,
        message: window.message,
        starts_at: window.starts_at,
        ends_at: window.ends_at,
        applies_to_all: window.applies_to_all,
    })
    .await
}

async fn form_page(window: WindowForm) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Maintenance/Form",
        props! { window, monitors => monitor_choices().await? },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreWindow {
    #[validate(required, max_length(255))]
    title: String,
    message: Option<String>,
    #[validate(required, label = "start time")]
    starts_at: Timestamp,
    ends_at: Option<Timestamp>,
    #[serde(default)]
    applies_to_all: bool,
    #[serde(default)]
    monitor_ids: Vec<Uuid>,
}

impl StoreWindow {
    async fn input(self) -> laravel::Result<MaintenanceWindowInput> {
        Ok(MaintenanceWindowInput {
            title: Some(self.title),
            message: Some(self.message),
            starts_at: Some(self.starts_at),
            ends_at: Some(self.ends_at),
            applies_to_all: Some(self.applies_to_all),
            monitor_ids: Some(known_monitors(self.monitor_ids).await?),
        })
    }
}

pub async fn store(Valid(form): Valid<StoreWindow>) -> laravel::Result<Redirect> {
    save_maintenance_window(form.input().await?, None).await.for_form()?;

    toast("Maintenance window created.", redirect!(index))
}

pub async fn update(
    maintenance_window: MaintenanceWindow,
    Valid(form): Valid<StoreWindow>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(editable(&maintenance_window), 403)?;
    save_maintenance_window(form.input().await?, Some(maintenance_window))
        .await
        .for_form()?;

    toast("Maintenance window saved.", redirect!(index))
}

pub async fn end(maintenance_window: MaintenanceWindow) -> laravel::Result<Redirect> {
    let window = end_maintenance_window(maintenance_window).await?;
    let message = if window.cancelled_at.is_some() {
        "Maintenance cancelled."
    } else {
        "Maintenance ended."
    };

    toast(message, redirect!(index))
}

pub async fn destroy(maintenance_window: MaintenanceWindow) -> laravel::Result<Redirect> {
    maintenance_window.delete().await?;

    toast("Maintenance window deleted.", redirect!(index))
}
