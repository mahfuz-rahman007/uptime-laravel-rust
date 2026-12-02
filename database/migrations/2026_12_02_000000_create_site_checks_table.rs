use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("site_checks", |table| {
            table.id();
            table.string("url");
            table.integer("status").nullable();
            table.big_integer("response_ms");
            table.timestamp("created_at").index();
        })
        .await
}
