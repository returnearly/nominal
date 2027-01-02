use app::actions::{prune_check_results, rollup_check_aggregates};
use app::enums::{AggregateGranularity, MonitorType};
use app::models::{CheckAggregate, CheckResult, Monitor, Probe};
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

async fn monitor(retention_days: i32) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
        retention_days,
    })
    .await
}

async fn result(
    monitor: &Monitor,
    probe_id: Option<Uuid>,
    checked_at: Timestamp,
    success: bool,
    latency_ms: Option<i32>,
) -> laravel::Result<CheckResult> {
    create!(CheckResult {
        monitor_id: monitor.id,
        probe_id,
        checked_at,
        success,
        latency_ms,
    })
    .await
}

async fn aggregate(
    monitor: &Monitor,
    probe_id: Option<Uuid>,
    granularity: AggregateGranularity,
    period_start: Timestamp,
) -> laravel::Result<CheckAggregate> {
    let condition = match probe_id {
        Some(probe_id) => CheckAggregate::probe_id.eq(probe_id),
        None => CheckAggregate::probe_id.is_null(),
    };

    Ok(CheckAggregate::query()
        .filter(
            CheckAggregate::monitor_id.eq(monitor.id)
                & condition
                & CheckAggregate::granularity.eq(granularity)
                & CheckAggregate::period_start.eq(period_start),
        )
        .first()
        .await?
        .expect("aggregate row"))
}

#[laravel::test]
async fn rolls_an_hour_into_probe_and_monitor_aggregates(_app: Application) -> laravel::Result<()> {
    let monitor = monitor(30).await?;
    let east = create!(Probe {
        slug: "east",
        name: "East",
        queue: "east"
    })
    .await?;
    let west = create!(Probe {
        slug: "west",
        name: "West",
        queue: "west"
    })
    .await?;
    let hour = at("2026-12-02T10:00:00Z");
    let minute = |n: i64| hour + SignedDuration::from_secs(n * 60);

    result(&monitor, Some(east.id), minute(1), true, Some(100)).await?;
    result(&monitor, Some(east.id), minute(2), true, Some(201)).await?;
    result(&monitor, Some(east.id), minute(3), false, None).await?;
    result(&monitor, Some(west.id), minute(4), true, Some(50)).await?;
    result(&monitor, Some(west.id), minute(90), true, Some(50)).await?;

    let written = rollup_check_aggregates(Some(minute(30))).await?;
    assert_eq!(written, 6);

    let east_hour = aggregate(&monitor, Some(east.id), AggregateGranularity::Hour, hour).await?;
    assert_eq!((east_hour.up_count, east_hour.down_count), (2, 1));
    assert_eq!(east_hour.avg_latency_ms, Some(151));

    let all_hour = aggregate(&monitor, None, AggregateGranularity::Hour, hour).await?;
    assert_eq!((all_hour.up_count, all_hour.down_count), (3, 1));
    assert_eq!(all_hour.avg_latency_ms, Some(117));

    let day = at("2026-12-02T00:00:00Z");
    let all_day = aggregate(&monitor, None, AggregateGranularity::Day, day).await?;
    assert_eq!((all_day.up_count, all_day.down_count), (3, 1));
    assert_eq!(all_day.avg_latency_ms, Some(117));

    rollup_check_aggregates(Some(hour + SignedDuration::from_secs(3600))).await?;
    let all_day = aggregate(&monitor, None, AggregateGranularity::Day, day).await?;
    assert_eq!((all_day.up_count, all_day.down_count), (4, 1));
    assert_eq!(all_day.avg_latency_ms, Some(104));

    rollup_check_aggregates(Some(minute(30))).await?;
    assert_eq!(CheckAggregate::query().count().await?, 8);

    Ok(())
}

#[laravel::test]
async fn prunes_results_past_each_monitors_retention(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-02T12:00:00Z"));
    let short = monitor(7).await?;
    let long = monitor(90).await?;
    let old = at("2026-11-01T12:00:00Z");
    let recent = at("2026-11-30T12:00:00Z");

    for monitor in [&short, &long] {
        result(monitor, None, old, true, None).await?;
        result(monitor, None, recent, true, None).await?;
        for (period_start, granularity) in [
            (old, AggregateGranularity::Hour),
            (old, AggregateGranularity::Day),
            (at("2026-06-01T12:00:00Z"), AggregateGranularity::Hour),
            (at("2026-06-01T12:00:00Z"), AggregateGranularity::Day),
            (at("2025-06-01T12:00:00Z"), AggregateGranularity::Day),
        ] {
            create!(CheckAggregate {
                monitor_id: monitor.id,
                period_start,
                granularity,
            })
            .await?;
        }
    }

    let mut gone = monitor(30).await?;
    result(&gone, None, recent, true, None).await?;
    create!(CheckAggregate {
        monitor_id: gone.id,
        period_start: recent,
        granularity: AggregateGranularity::Day,
    })
    .await?;
    gone.soft_delete().await?;

    assert_eq!(prune_check_results().await?, 2);
    assert_eq!(short.check_results().count().await?, 1);
    assert_eq!(long.check_results().count().await?, 2);
    assert_eq!(short.check_aggregates().count().await?, 3);
    assert_eq!(long.check_aggregates().count().await?, 3);
    assert_eq!(gone.check_results().count().await?, 0);
    assert_eq!(gone.check_aggregates().count().await?, 0);

    Ok(())
}
