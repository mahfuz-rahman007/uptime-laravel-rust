use app::models::Site;
use laravel::http::client;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn the_api_lists_each_sites_health(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("xcloud.host", 503);
    app.tick("check-sites").await?;
    let down = Site::query().filter(Site::url.eq("https://xcloud.host")).first().await?.unwrap();

    let body = app.get("/api/sites").await.assert_ok().json();

    let sites = body.as_array().unwrap();
    assert_eq!(sites.len() as u64, Site::query().count().await?);
    let entry = sites.iter().find(|site| site["id"] == down.id).unwrap();
    assert_eq!(entry["url"], "https://xcloud.host");
    assert_eq!(entry["health"], "down");
    assert_eq!(entry["uptime_24h"], 0.0);
    assert!(entry["p95_ms"].is_number());
    assert!(entry["open_incident"].is_boolean());

    Ok(())
}
