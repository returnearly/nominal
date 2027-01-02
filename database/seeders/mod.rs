use laravel::db::seeder;
use laravel::model::create;

use crate::models::Probe;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    default_probe().await
}

/// Ensures the local default probe exists for check dispatch queues.
#[seeder]
pub async fn default_probe() -> laravel::Result<()> {
    if Probe::query().filter(Probe::slug.eq("local")).first().await?.is_some() {
        return Ok(());
    }

    create!(Probe {
        slug: "local",
        name: "Local",
        queue: "checks.local",
        enabled: true,
        is_default: true,
    })
    .await?;

    Ok(())
}

/// Seeds the default probe on a fresh install, leaving setups that replaced it alone.
#[seeder]
pub async fn first_probe() -> laravel::Result<()> {
    if Probe::query().exists().await? {
        return Ok(());
    }

    default_probe().await
}
