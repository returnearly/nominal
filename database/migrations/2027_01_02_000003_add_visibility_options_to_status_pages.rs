use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("status_pages", |table| {
            table.boolean("show_check_details").default(false);
            table.boolean("show_tags").default(false);
            table.boolean("show_maintenance_details").default(false);
        })
        .await
}
