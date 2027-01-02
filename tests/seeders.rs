use app::models::Probe;
use app::seeders;
use laravel::testing::prelude::*;

#[laravel::test]
async fn default_probe_seeder_is_idempotent(_app: Application) -> laravel::Result<()> {
    seeders::default_probe().await?;
    seeders::default_probe().await?;

    let probe = Probe::query()
        .filter(Probe::slug.eq("local"))
        .first()
        .await?
        .expect("local probe");

    assert_eq!(probe.name, "Local");
    assert_eq!(probe.queue, "checks.local");
    assert!(probe.enabled && probe.is_default);
    assert_eq!(Probe::query().filter(Probe::slug.eq("local")).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn first_probe_seeder_leaves_existing_probes_alone(_app: Application) -> laravel::Result<()> {
    seeders::first_probe().await?;
    let mut probe = Probe::query().first_or_fail().await?;
    laravel::model::update!(probe { slug: "east" }).await?;

    seeders::first_probe().await?;
    assert_eq!(Probe::query().pluck(Probe::slug).await?, ["east"]);

    Ok(())
}
