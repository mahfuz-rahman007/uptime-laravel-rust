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
    let down = Site::query()
        .filter(Site::url.eq("https://xcloud.host"))
        .first()
        .await?
        .unwrap();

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

#[laravel::test]
async fn the_api_is_throttled_per_ip(app: Application) {
    for _ in 0..60 {
        app.get("/api/version").await.assert_ok();
    }

    app.get("/api/version")
        .await
        .assert_status(429)
        .assert_header("x-ratelimit-remaining", "0");
    app.get("/api/version").with_ip([203, 0, 113, 7]).await.assert_ok();

    app.travel(2.minutes());

    app.get("/api/version").await.assert_ok();
}
