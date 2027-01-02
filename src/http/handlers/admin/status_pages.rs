use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::incidents::IncidentRow;
use super::list::{ListQuery, Selection, both, deleted};
use super::{FormErrors, PER_PAGE, choices, known_monitors, monitor_choices, toast};
use crate::actions::{StatusPageInput, StatusPageListingInput, save_status_page};
use crate::enums::StatusPageTheme;
use crate::models::{Incident, StatusPage, StatusPageMonitor};

#[derive(Serialize)]
struct PageRow {
    id: Uuid,
    name: String,
    slug: String,
    path: String,
    published: bool,
    protected: bool,
    custom_domain: Option<String>,
    monitor_count: u64,
    updated_at: Timestamp,
}

pub async fn index(Query(filters): Query<ListQuery>) -> laravel::Result<Page> {
    let sort = filters.sort(&["name", "updated_at"], ("name", false));

    let pages = StatusPage::query()
        .with_count(StatusPage::monitors)
        .filter(filters.search().map(|q| {
            StatusPage::name.contains(q) | StatusPage::slug.contains(q) | StatusPage::custom_domain.contains(q)
        }))
        .order_by(sort.order(match sort.column {
            "updated_at" => both!(StatusPage::updated_at),
            _ => both!(StatusPage::name),
        }))
        .order_by(sort.order(both!(StatusPage::id)))
        .paginate(PER_PAGE)
        .await?
        .appends(&filters)
        .map(|page| PageRow {
            id: page.id,
            path: page.path(),
            protected: page.is_password_protected(),
            monitor_count: page.monitors.count(),
            name: page.name,
            slug: page.slug,
            published: page.published,
            custom_domain: page.custom_domain,
            updated_at: page.updated_at,
        });

    Ok(inertia::render("StatusPages/Index", props! { pages, filters }))
}

#[derive(Serialize)]
struct Listing {
    monitor_id: Uuid,
    public_name: Option<String>,
}

#[derive(Serialize)]
struct PageForm {
    id: Option<Uuid>,
    name: String,
    slug: String,
    custom_domain: Option<String>,
    headline: Option<String>,
    description: Option<String>,
    logo_url: Option<String>,
    favicon_url: Option<String>,
    footer_text: Option<String>,
    custom_css: Option<String>,
    theme: StatusPageTheme,
    published: bool,
    show_targets: bool,
    show_check_details: bool,
    show_tags: bool,
    show_maintenance_details: bool,
    password_protected: bool,
    refresh_seconds: i32,
    listings: Vec<Listing>,
}

pub async fn create() -> laravel::Result<Page> {
    form_page(
        PageForm {
            id: None,
            name: String::new(),
            slug: String::new(),
            custom_domain: None,
            headline: None,
            description: None,
            logo_url: None,
            favicon_url: None,
            footer_text: None,
            custom_css: None,
            theme: StatusPageTheme::Dark,
            published: false,
            show_targets: false,
            show_check_details: false,
            show_tags: false,
            show_maintenance_details: false,
            password_protected: false,
            refresh_seconds: 30,
            listings: Vec::new(),
        },
        None,
        Vec::new(),
    )
    .await
}

pub async fn edit(status_page: StatusPage) -> laravel::Result<Page> {
    let mut page = status_page;
    page.load((
        StatusPage::listings.query(|listings| listings.order_by(StatusPageMonitor::sort.asc())),
        StatusPage::monitors,
    ))
    .await?;

    let listings = page
        .listings
        .iter()
        .filter(|listing| page.monitors.iter().any(|monitor| monitor.id == listing.monitor_id))
        .map(|listing| Listing {
            monitor_id: listing.monitor_id,
            public_name: listing.public_name.clone(),
        })
        .collect();
    let incidents = page
        .incidents()
        .with(Incident::status_page)
        .order_by(Incident::started_at.desc())
        .limit(20)
        .get()
        .await?
        .into_iter()
        .map(IncidentRow::new)
        .collect();
    let path = page.published.then(|| page.path());

    form_page(
        PageForm {
            id: Some(page.id),
            password_protected: page.is_password_protected(),
            name: page.name,
            slug: page.slug,
            custom_domain: page.custom_domain,
            headline: page.headline,
            description: page.description,
            logo_url: page.logo_url,
            favicon_url: page.favicon_url,
            footer_text: page.footer_text,
            custom_css: page.custom_css,
            theme: page.theme,
            published: page.published,
            show_targets: page.show_targets,
            show_check_details: page.show_check_details,
            show_tags: page.show_tags,
            show_maintenance_details: page.show_maintenance_details,
            refresh_seconds: page.refresh_seconds,
            listings,
        },
        path,
        incidents,
    )
    .await
}

async fn form_page(page: PageForm, path: Option<String>, incidents: Vec<IncidentRow>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "StatusPages/Form",
        props! {
            page,
            path,
            incidents,
            monitors => monitor_choices().await?,
            themes => choices(StatusPageTheme::ALL, StatusPageTheme::as_str, StatusPageTheme::label),
        },
    ))
}

#[laravel::input]
pub struct ListingInput {
    #[validate(required, label = "monitor")]
    monitor_id: Uuid,
    #[validate(max_length(255))]
    public_name: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePage {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(
        required,
        max_length(64),
        regex(r"\A[A-Za-z0-9_-]+\z").message("Use letters, numbers, dashes, and underscores only.")
    )]
    slug: String,
    #[validate(max_length(255))]
    custom_domain: Option<String>,
    #[validate(max_length(255))]
    headline: Option<String>,
    description: Option<String>,
    #[validate(max_length(255), label = "logo URL")]
    logo_url: Option<String>,
    #[validate(max_length(255), label = "favicon URL")]
    favicon_url: Option<String>,
    #[validate(max_length(255))]
    footer_text: Option<String>,
    custom_css: Option<String>,
    #[validate(required)]
    theme: StatusPageTheme,
    #[serde(default)]
    published: bool,
    #[serde(default)]
    show_targets: bool,
    show_check_details: Option<bool>,
    show_tags: Option<bool>,
    show_maintenance_details: Option<bool>,
    #[serde(default)]
    password_protected: bool,
    #[validate(max_length(255))]
    password: Option<String>,
    #[validate(required, min_value(0), max_value(86_400))]
    refresh_seconds: i32,
    #[validate(distinct(monitor_id))]
    #[serde(default)]
    listings: Vec<ListingInput>,
}

impl StorePage {
    async fn save(self, page: Option<StatusPage>) -> laravel::Result<StatusPage> {
        let mut errors = InvalidInput::new();
        let custom_domain = StatusPage::normalize_domain(self.custom_domain.as_deref());

        let mut taken = StatusPage::slug.eq(&self.slug);
        if let Some(page) = &page {
            taken &= StatusPage::id.ne(page.id);
        }
        if StatusPage::query().filter(taken).exists().await? {
            errors.add("slug", "The slug has already been taken.");
        }

        if let Some(domain) = &custom_domain {
            let mut taken = StatusPage::custom_domain.eq(domain);
            if let Some(page) = &page {
                taken &= StatusPage::id.ne(page.id);
            }

            if StatusPage::host_matches_app(domain) {
                errors.add("custom_domain", "That is Nominal's own domain.");
            } else if StatusPage::query().filter(taken).exists().await? {
                errors.add("custom_domain", "Another status page uses that domain.");
            }
        }

        let protected = page.as_ref().is_some_and(StatusPage::is_password_protected);
        if self.password_protected && self.password.is_none() && !protected {
            errors.add("password", "Enter a password, or turn password protection off.");
        }

        let known = known_monitors(self.listings.iter().map(|listing| listing.monitor_id).collect()).await?;
        for (index, listing) in self.listings.iter().enumerate() {
            if !known.contains(&listing.monitor_id) {
                errors.add(format!("listings.{index}.monitor_id"), "That monitor no longer exists.");
            }
        }

        if !errors.is_empty() {
            return Err(errors.into());
        }

        let password = match (self.password_protected, self.password) {
            (false, _) => Some(None),
            (true, Some(password)) => Some(Some(password)),
            (true, None) => None,
        };
        let text = |value: Option<String>| Some(value.unwrap_or_default());
        let input = StatusPageInput {
            name: Some(self.name),
            slug: Some(self.slug),
            custom_domain: Some(custom_domain),
            headline: text(self.headline),
            description: text(self.description),
            logo_url: text(self.logo_url),
            favicon_url: text(self.favicon_url),
            footer_text: text(self.footer_text),
            custom_css: text(self.custom_css),
            theme: Some(self.theme),
            published: Some(self.published),
            show_targets: Some(self.show_targets),
            show_check_details: self.show_check_details,
            show_tags: self.show_tags,
            show_maintenance_details: self.show_maintenance_details,
            password,
            refresh_seconds: Some(self.refresh_seconds),
            listings: Some(
                self.listings
                    .into_iter()
                    .map(|listing| StatusPageListingInput {
                        monitor_id: listing.monitor_id,
                        public_name: listing.public_name,
                    })
                    .collect(),
            ),
        };

        laravel::db::transaction(async |_| save_status_page(input, page).await.for_form()).await
    }
}

pub async fn store(Valid(form): Valid<StorePage>) -> laravel::Result<Redirect> {
    let page = form.save(None).await?;

    toast("Status page created.", redirect!(edit, &page))
}

pub async fn update(status_page: StatusPage, Valid(form): Valid<StorePage>) -> laravel::Result<Redirect> {
    let page = form.save(Some(status_page)).await?;

    toast("Status page saved.", redirect!(edit, &page))
}

pub async fn destroy(status_page: StatusPage) -> laravel::Result<Redirect> {
    status_page.delete().await?;

    toast("Status page deleted.", redirect!(index))
}

pub async fn destroy_many(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
    let count = StatusPage::query()
        .filter(StatusPage::id.is_in(selection.ids))
        .delete()
        .await?;

    deleted(count, "status page", "status pages")
}
