use app::models::Site;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn site_id(url: &str) -> i64 {
    Site::query()
        .filter(Site::url.eq(url))
        .first()
        .await
        .unwrap()
        .unwrap()
        .id
}

#[laravel::test]
async fn an_up_site_gets_a_green_percentage_badge(app: Application) -> laravel::Result<()> {
    let _http = client::fake();
    app.tick("check-sites").await?;
    let id = site_id("https://laravel.com").await;

    let response = app.get(format!("/sites/{id}/badge.svg")).await;
    response
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("cache-control", "public, max-age=30")
        .assert_header_present("etag")
        .assert_cookie_missing("laravel_session");
    let body = response.text();
    assert!(body.starts_with("<svg"));
    assert!(body.contains(">uptime<") && body.contains(">100.0%<") && body.contains("#4c1"));

    Ok(())
}

#[laravel::test]
async fn a_down_site_gets_a_red_down_badge(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("xcloud.host", 503);
    app.tick("check-sites").await?;
    let id = site_id("https://xcloud.host").await;

    let body = app.get(format!("/sites/{id}/badge.svg")).await.assert_ok().text();

    assert!(body.contains(">down<") && body.contains("#e05d44"));

    Ok(())
}

#[laravel::test]
async fn a_matching_etag_gets_not_modified(app: Application) -> laravel::Result<()> {
    let _http = client::fake();
    app.tick("check-sites").await?;
    let path = format!("/sites/{}/badge.svg", site_id("https://laravel.com").await);
    let etag = app.get(&path).await.header("etag").unwrap().to_owned();

    app.get(&path).header("if-none-match", &etag).await.assert_status(304);
    app.get(&path).header("if-none-match", "\"other\"").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_site_without_checks_is_unknown_and_a_missing_site_is_404(app: Application) -> laravel::Result<()> {
    let site = create!(Site {
        url: "https://example.org"
    })
    .await?;

    let body = app
        .get(format!("/sites/{}/badge.svg", site.id))
        .await
        .assert_ok()
        .text();
    assert!(body.contains(">unknown<"));

    app.get("/sites/999999/badge.svg").await.assert_not_found();

    Ok(())
}
