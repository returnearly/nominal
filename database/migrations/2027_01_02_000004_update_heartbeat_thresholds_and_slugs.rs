use laravel::db::Transaction;

/// Heartbeat links still on the old default thresholds alert and recover on the first result,
/// and deleted monitors give up their heartbeat slugs.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "UPDATE monitor_notification_channel SET failure_threshold = 1
         WHERE failure_threshold = 3 AND monitor_id IN (SELECT id FROM monitors WHERE type = 'heartbeat')",
        "UPDATE monitor_notification_channel SET success_threshold = 1
         WHERE success_threshold = 2 AND monitor_id IN (SELECT id FROM monitors WHERE type = 'heartbeat')",
        "UPDATE monitors SET heartbeat_slug = NULL, heartbeat_slug_enabled = FALSE WHERE deleted_at IS NOT NULL",
    ] {
        tx.query(sql).statement().await?;
    }

    Ok(())
}
