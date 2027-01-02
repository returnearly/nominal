use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.integer("heartbeat_grace_seconds").default(0);
            table.string("starttls").default("auto");
            table.string("request_body_encoding").default("text");
        })
        .await
}
