use laravel::db::Condition;
use laravel::hash::PasswordHash;
use laravel::model::{BelongsToMany, HasMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::enums::{StatusPageHealth, StatusPageTheme};
use crate::models::{Incident, Monitor, StatusPageMonitor};

#[model]
pub struct StatusPage {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub custom_domain: Option<String>,
    pub headline: Option<String>,
    pub description: Option<String>,
    pub logo_url: Option<String>,
    pub favicon_url: Option<String>,
    pub footer_text: Option<String>,
    pub custom_css: Option<String>,
    #[default]
    pub theme: StatusPageTheme,
    #[default]
    pub published: bool,
    #[default]
    pub show_targets: bool,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[default]
    pub refresh_seconds: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub listings: HasMany<StatusPageMonitor>,
    /// Read-only: attaching through this relationship can't fill the join table's UUID key, so
    /// create `StatusPageMonitor` rows instead...
    #[belongs_to_many(table = "status_page_monitor", filter = Monitor::deleted_at.is_null())]
    pub monitors: BelongsToMany<Monitor>,
    #[has_many]
    pub incidents: HasMany<Incident>,
}

impl StatusPage {
    pub fn is_published() -> Condition {
        StatusPage::published.eq(true)
    }

    pub fn is_password_protected(&self) -> bool {
        self.password.is_some()
    }

    pub fn password_session_key(&self) -> String {
        format!("status-page.{}.unlocked", self.id)
    }

    pub fn path(&self) -> String {
        format!("/status/{}", self.slug)
    }

    pub fn incident_path(&self, incident: &Incident, on_custom_domain: bool) -> String {
        if on_custom_domain {
            return format!("/incidents/{}", incident.id);
        }

        format!("/status/{}/incidents/{}", self.slug, incident.id)
    }

    /// Reduces user input such as `https://Status.Example.com:443/path` to a bare host...
    pub fn normalize_domain(domain: Option<&str>) -> Option<String> {
        let domain = domain?.trim().to_lowercase();
        let domain = domain
            .strip_prefix("https://")
            .or_else(|| domain.strip_prefix("http://"))
            .unwrap_or(&domain);
        let host = domain.split('/').next().unwrap_or_default();
        let host = host.split(':').next().unwrap_or_default().trim_matches('.');

        (!host.is_empty()).then(|| host.to_string())
    }

    pub fn path_url(&self) -> String {
        laravel::url::to(&self.path())
    }

    /// The custom domain with `APP_URL`'s scheme, or the path URL on the app's own host.
    pub fn public_url(&self) -> String {
        let Some(domain) = self.custom_domain.as_deref().filter(|domain| !domain.trim().is_empty()) else {
            return self.path_url();
        };

        let scheme = url::Url::parse(&laravel::config().app.url)
            .map(|url| url.scheme().to_string())
            .unwrap_or_else(|_| "https".into());

        format!("{scheme}://{domain}")
    }

    /// Whether `host` is the app's own host from `APP_URL`, which never serves a custom domain page.
    pub fn host_matches_app(host: &str) -> bool {
        let Some(app_host) = url::Url::parse(&laravel::config().app.url)
            .ok()
            .and_then(|url| url.host_str().map(String::from))
        else {
            return false;
        };

        Self::normalize_domain(Some(host)).unwrap_or_default()
            == Self::normalize_domain(Some(&app_host)).unwrap_or_default()
    }

    pub async fn health(&self) -> laravel::Result<StatusPageHealth> {
        let monitors = self.monitors().query().get().await?;
        let mut statuses = Vec::new();

        for monitor in monitors.iter().filter(|monitor| monitor.enabled) {
            statuses.push(monitor.effective_status().await?);
        }

        let incidents: Vec<_> = self
            .incidents()
            .get()
            .await?
            .iter()
            .map(|incident| (incident.is_active(), incident.is_maintenance(), incident.impact))
            .collect();

        Ok(StatusPageHealth::from_statuses(&statuses, &incidents))
    }
}
