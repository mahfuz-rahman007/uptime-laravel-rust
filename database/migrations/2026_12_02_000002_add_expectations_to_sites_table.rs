use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sites", |table| {
            table.integer("expected_status").nullable();
            table.string("keyword").length(100).nullable();
        })
        .await
}
