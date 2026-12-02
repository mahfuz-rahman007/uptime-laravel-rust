use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("site_checks", |table| {
            table.timestamp("cert_expires_at").nullable();
        })
        .await
}
