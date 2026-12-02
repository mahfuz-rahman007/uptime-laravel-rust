use laravel::db::{self, AnyTransaction, values};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sites", |table| {
            table.id();
            table.string("url").unique();
            table.timestamp("created_at");
        })
        .await?;

    let created_at = laravel::now().timestamp();

    let sites: Vec<_> = [
        "https://xcloud.host",
        "https://laravel.com",
        "https://www.rust-lang.org",
        "https://github.com",
        "https://www.php.net",
        "https://wordpress.org",
        "https://nodejs.org",
        "https://vite.dev",
    ]
    .into_iter()
    .map(|url| values! { url: url, created_at: created_at })
    .collect();

    db::table("sites").insert(sites).await?;

    Ok(())
}
