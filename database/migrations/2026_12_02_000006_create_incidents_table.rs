use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("incidents", |table| {
            table.id();
            table.big_integer("site_id");
            table.timestamp("started_at");
            table.timestamp("resolved_at").nullable();
            table.text("cause").nullable();

            table.index("site_id");
        })
        .await
}
