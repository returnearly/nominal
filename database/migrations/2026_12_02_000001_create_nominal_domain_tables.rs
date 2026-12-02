use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Databases migrated by the PHP app already hold this schema and share the migrations table...
    if tx.schema().has_table("monitors").await? {
        return Ok(());
    }

    tx.schema()
        .create("probes", |table| {
            table.uuid("id").primary();
            table.string("slug").unique();
            table.string("name");
            table.string("queue");
            table.boolean("enabled").default(true);
            table.boolean("is_default").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("monitors", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.text("description").nullable();
            table.jsonb("tags").nullable();
            table.string("type");
            table.boolean("enabled").default(true);
            table.integer("interval_seconds").default(60);
            table.integer("timeout_seconds").default(10);
            table.string("ip_family").default("any");
            table.string("target");
            table.string("method").nullable();
            table.text("request_headers").nullable();
            table.text("request_body").nullable();
            table.string("dns_query_name").nullable();
            table.string("dns_query_type").nullable();
            table.string("heartbeat_token").length(64).nullable().unique();
            table.string("heartbeat_slug").length(64).nullable().unique();
            table.boolean("heartbeat_slug_enabled").default(false);
            table.boolean("follow_redirects").default(true);
            table.boolean("verify_tls").default(true);
            table.text("proxy_url").nullable();
            table.string("status").default("pending");
            table.timestamp("last_checked_at").nullable();
            table.timestamp("last_heartbeat_at").nullable();
            table.timestamp("heartbeat_started_at").nullable();
            table.timestamp("next_check_at").nullable().index();
            table.timestamp("last_status_changed_at").nullable();
            table.integer("consecutive_successes").default(0);
            table.integer("consecutive_failures").default(0);
            table.integer("retention_days").default(30);
            table.timestamps();
            table.soft_deletes();

            table.index(["enabled", "next_check_at"]);
        })
        .await?;

    tx.schema()
        .create("monitor_probe", |table| {
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();
            table.foreign_uuid("probe_id").constrained().cascade_on_delete();

            table.primary(["monitor_id", "probe_id"]);
            table.index(["probe_id"]);
        })
        .await?;

    tx.schema()
        .create("monitor_conditions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();
            table.string("expression");
            table.integer("sort").default(0);
            table.timestamps();

            table.index(["monitor_id", "sort"]);
        })
        .await?;

    tx.schema()
        .create("check_results", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("monitor_id").index().constrained().cascade_on_delete();
            table.foreign_uuid("probe_id").nullable().index().constrained().null_on_delete();
            table.timestamp("checked_at").index();
            table.boolean("success");
            table.integer("latency_ms").nullable();
            table.small_integer("http_status").nullable();
            table.string("resolved_ip").nullable();
            table.timestamp("certificate_expires_at").nullable();
            table.timestamp("domain_expires_at").nullable();
            table.text("message").nullable();
            table.json("condition_results").nullable();

            table.index(["monitor_id", "checked_at", "id"]);
        })
        .await?;

    tx.schema()
        .create("check_aggregates", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();
            table.uuid("probe_id").nullable();
            table.timestamp("period_start");
            table.string("granularity");
            table.integer("up_count").default(0);
            table.integer("down_count").default(0);
            table.integer("avg_latency_ms").nullable();

            table
                .unique(["monitor_id", "probe_id", "period_start", "granularity"])
                .name("check_aggregates_unique");
        })
        .await?;

    tx.schema()
        .create("notification_channels", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.string("type");
            table.text("config");
            table.integer("minimum_open_seconds").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("monitor_notification_channel", |table| {
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();
            table.foreign_uuid("notification_channel_id").constrained().cascade_on_delete();
            table.integer("failure_threshold").default(3);
            table.integer("success_threshold").default(2);
            table.boolean("send_on_resolved").default(true);
            table.integer("reminder_interval_seconds").nullable();
            table.boolean("triggered").default(false);
            table.timestamp("triggered_at").nullable();
            table.timestamp("last_notified_at").nullable();

            table
                .primary(["monitor_id", "notification_channel_id"])
                .name("monitor_notification_channel_primary");
            table.index(["notification_channel_id"]);
        })
        .await?;

    tx.schema()
        .create("status_pages", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.string("slug").unique();
            table.string("custom_domain").nullable().unique();
            table.string("headline").nullable();
            table.text("description").nullable();
            table.string("logo_url").nullable();
            table.string("favicon_url").nullable();
            table.string("footer_text").nullable();
            table.text("custom_css").nullable();
            table.string("theme").default("dark");
            table.boolean("published").default(false);
            table.boolean("show_targets").default(false);
            table.string("password").nullable();
            table.integer("refresh_seconds").default(30);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("status_page_monitor", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("status_page_id").constrained().cascade_on_delete();
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();
            table.string("public_name").nullable();
            table.integer("sort").default(0);
            table.timestamps();

            table.unique(["status_page_id", "monitor_id"]);
            table.index(["monitor_id"]);
        })
        .await?;

    tx.schema()
        .create("incidents", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("status_page_id").index().constrained().cascade_on_delete();
            table.string("title");
            table.string("status");
            table.string("impact");
            table.timestamp("started_at");
            table.timestamp("resolved_at").nullable();
            table.timestamps();

            table.index(["status_page_id", "started_at"]);
        })
        .await?;

    tx.schema()
        .create("incident_updates", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("incident_id").index().constrained().cascade_on_delete();
            table.string("status");
            table.text("message");
            table.timestamp("posted_at");
            table.timestamps();

            table.index(["incident_id", "posted_at"]);
        })
        .await?;

    tx.schema()
        .create("incident_monitor", |table| {
            table.foreign_uuid("incident_id").constrained().cascade_on_delete();
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();

            table.primary(["incident_id", "monitor_id"]);
            table.index(["monitor_id"]);
        })
        .await?;

    tx.schema()
        .create("maintenance_windows", |table| {
            table.uuid("id").primary();
            table.string("title");
            table.text("message").nullable();
            table.timestamp("starts_at").index();
            table.timestamp("ends_at").nullable().index();
            table.boolean("applies_to_all").default(false);
            table.timestamp("cancelled_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("maintenance_window_monitor", |table| {
            table.foreign_uuid("maintenance_window_id").constrained().cascade_on_delete();
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();

            table.primary(["maintenance_window_id", "monitor_id"]);
            table.index(["monitor_id"]);
        })
        .await?;

    tx.schema()
        .create("push_subscriptions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("notification_channel_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.text("endpoint");
            table.string("endpoint_hash").length(64).unique();
            table.string("public_key").length(512);
            table.string("auth_token").length(255);
            table.string("content_encoding").default("aes128gcm");
            table.string("user_agent").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("scheduled_reports", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.boolean("enabled").default(true);
            table.string("type");
            table.string("cadence");
            table.string("send_time");
            table.small_integer("weekday").nullable();
            table.small_integer("day_of_month").nullable();
            table.string("scope");
            table.jsonb("tags").nullable();
            table.jsonb("recipients");
            table.timestamp("next_run_at").nullable().index();
            table.timestamp("last_sent_at").nullable();
            table.text("last_error").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("scheduled_report_monitor", |table| {
            table.foreign_uuid("scheduled_report_id").constrained().cascade_on_delete();
            table.foreign_uuid("monitor_id").constrained().cascade_on_delete();

            table.primary(["scheduled_report_id", "monitor_id"]);
        })
        .await?;

    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.morphs("tokenable");
            table.text("name");
            table.string("token").length(64).unique();
            table.text("abilities").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamp("expires_at").nullable().index();
            table.timestamps();
        })
        .await
}
