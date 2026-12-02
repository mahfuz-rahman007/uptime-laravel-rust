use app::models::{Site, SiteCheck};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_public_site_can_be_added(app: Application) {
    app.post("/sites")
        .form([("url", "https://1.1.1.1")])
        .await
        .assert_redirect_to("/uptime")
        .assert_valid(&[]);

    app.assert_database_has("sites", json!({ "url": "https://1.1.1.1" }))
        .await;
}

#[laravel::test]
async fn unsafe_invalid_and_duplicate_sites_are_rejected(app: Application) -> laravel::Result<()> {
    let sites = Site::query().count().await?;

    for url in [
        "",
        "not a url",
        "ftp://1.1.1.1",
        "https://user:secret@1.1.1.1",
        "http://localhost:8000",
        "http://127.0.0.1",
        "http://2130706433",
        "http://169.254.169.254",
        "http://[::1]",
        "https://xcloud.host",
    ] {
        app.post("/sites")
            .from("/uptime")
            .form([("url", url)])
            .await
            .assert_redirect_back_with_errors(&["url"]);
    }

    app.assert_database_count("sites", sites).await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_only_its_own_checks(app: Application) -> laravel::Result<()> {
    let site = create!(Site { url: "https://1.1.1.1" }).await?;

    for url in ["https://1.1.1.1", "https://xcloud.host"] {
        create!(SiteCheck {
            url,
            status: 200,
            response_ms: 100
        })
        .await?;
    }

    app.delete(format!("/sites/{}", site.id))
        .await
        .assert_redirect_to("/uptime");

    app.assert_database_missing("sites", json!({ "url": "https://1.1.1.1" }))
        .await;
    app.assert_database_missing("site_checks", json!({ "url": "https://1.1.1.1" }))
        .await;
    app.assert_database_has("site_checks", json!({ "url": "https://xcloud.host" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_missing_site_returns_a_404(app: Application) {
    app.delete("/sites/999999").await.assert_not_found();
}

#[laravel::test]
async fn expectations_are_saved_and_validated(app: Application) -> laravel::Result<()> {
    app.post("/sites")
        .form([
            ("url", "https://1.1.1.1"),
            ("expected_status", "204"),
            ("keyword", "ok"),
        ])
        .await
        .assert_redirect_to("/uptime")
        .assert_valid(&[]);
    app.assert_database_has(
        "sites",
        json!({ "url": "https://1.1.1.1", "expected_status": 204, "keyword": "ok" }),
    )
    .await;

    let too_long = "k".repeat(101);
    for (status, keyword) in [("99", "ok"), ("600", "ok"), ("abc", "ok"), ("200", too_long.as_str())] {
        app.post("/sites")
            .from("/uptime")
            .form([
                ("url", "https://8.8.8.8"),
                ("expected_status", status),
                ("keyword", keyword),
            ])
            .await
            .assert_redirect_back_with_errors(&[if keyword.len() > 100 {
                "keyword"
            } else {
                "expected_status"
            }]);
    }
    app.assert_database_missing("sites", json!({ "url": "https://8.8.8.8" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn site_writes_are_throttled_per_ip(app: Application) {
    for _ in 0..10 {
        app.delete("/sites/999999").await.assert_not_found();
    }

    app.post("/sites")
        .form([("url", "https://1.1.1.1")])
        .await
        .assert_status(429);
    app.post("/sites")
        .with_ip([203, 0, 113, 7])
        .form([("url", "https://1.1.1.1")])
        .await
        .assert_redirect_to("/uptime");

    app.travel(2.minutes());

    app.delete("/sites/999999").await.assert_not_found();
}

#[laravel::test]
async fn no_sites_can_be_added_past_the_limit(app: Application) -> laravel::Result<()> {
    for i in Site::query().count().await?..100 {
        create!(Site {
            url: format!("https://filler{i}.example")
        })
        .await?;
    }

    app.post("/sites")
        .form([("url", "https://1.1.1.1")])
        .await
        .assert_status(422);
    app.assert_database_missing("sites", json!({ "url": "https://1.1.1.1" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn public_read_endpoints_are_throttled(app: Application) {
    for _ in 0..60 {
        app.get("/uptime").await.assert_ok();
    }
    app.get("/uptime").await.assert_status(429);

    for _ in 0..100 {
        app.get("/sites/999999/badge.svg").await.assert_not_found();
    }
    for _ in 0..100 {
        app.get("/sites/999999/badge.svg").await;
    }
    app.get("/sites/999999/badge.svg").await.assert_status(429);
}
