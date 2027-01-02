use laravel::inertia::{self, Page, props};
use laravel::model::{create as insert, update as change};
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Serialize;

use super::list::{ListQuery, Selection, both, deleted};
use super::{PER_PAGE, toast};
use crate::actions::apply_probe_to_monitors;
use crate::models::Probe;

#[derive(Serialize)]
struct ProbeRow {
    id: Uuid,
    name: String,
    slug: String,
    queue: String,
    enabled: bool,
    is_default: bool,
    monitor_count: u64,
}

pub async fn index(Query(filters): Query<ListQuery>) -> laravel::Result<Page> {
    let sort = filters.sort(&["name", "slug"], ("name", false));

    let probes = Probe::query()
        .with_count(Probe::monitors)
        .filter(
            filters
                .search()
                .map(|q| Probe::name.contains(q) | Probe::slug.contains(q)),
        )
        .order_by(sort.order(match sort.column {
            "slug" => both!(Probe::slug),
            _ => both!(Probe::name),
        }))
        .order_by(sort.order(both!(Probe::id)))
        .paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(|probe| ProbeRow {
            id: probe.id,
            monitor_count: probe.monitors.count(),
            name: probe.name,
            slug: probe.slug,
            queue: probe.queue,
            enabled: probe.enabled,
            is_default: probe.is_default,
        });

    Ok(inertia::render("Probes/Index", props! { probes, filters }))
}

pub async fn create() -> Page {
    inertia::render("Probes/Form", props! { probe => None::<Probe> })
}

pub async fn edit(probe: Probe) -> Page {
    inertia::render("Probes/Form", props! { probe })
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreProbe {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(64))]
    slug: String,
    #[validate(required, max_length(64))]
    queue: String,
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    apply_to_existing_monitors: bool,
}

impl StoreProbe {
    async fn save(self, probe: Option<Probe>) -> laravel::Result<String> {
        let Self {
            name,
            slug,
            queue,
            enabled,
            is_default,
            apply_to_existing_monitors,
        } = self;

        let mut taken = Probe::slug.eq(&slug);
        if let Some(probe) = &probe {
            taken &= Probe::id.ne(probe.id);
        }
        if Probe::query().filter(taken).exists().await? {
            return Err(super::invalid("slug", "The slug has already been taken."));
        }

        laravel::db::transaction(async |_| {
            let (probe, message) = match probe {
                Some(mut probe) => {
                    change!(probe {
                        name,
                        slug,
                        queue,
                        enabled,
                        is_default
                    })
                    .await?;
                    (probe, "Probe saved.")
                }
                None => {
                    let probe = insert!(Probe {
                        name,
                        slug,
                        queue,
                        enabled,
                        is_default
                    })
                    .await?;
                    (probe, "Probe created.")
                }
            };

            if is_default && apply_to_existing_monitors {
                let count = apply_probe_to_monitors(&probe).await?;
                return Ok(format!("{message} It now runs {count} monitors."));
            }

            Ok(message.to_string())
        })
        .await
    }
}

pub async fn store(Valid(form): Valid<StoreProbe>) -> laravel::Result<Redirect> {
    toast(form.save(None).await?, redirect!(index))
}

pub async fn update(probe: Probe, Valid(form): Valid<StoreProbe>) -> laravel::Result<Redirect> {
    toast(form.save(Some(probe)).await?, redirect!(index))
}

pub async fn destroy(probe: Probe) -> laravel::Result<Redirect> {
    probe.delete().await?;

    toast("Probe deleted.", redirect!(index))
}

pub async fn destroy_many(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
    let count = Probe::query().filter(Probe::id.is_in(selection.ids)).delete().await?;

    deleted(count, "probe", "probes")
}
