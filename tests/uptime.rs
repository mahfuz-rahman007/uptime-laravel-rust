use app::models::{Site, SiteCheck};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn checking_sites_records_each_result(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("xcloud.host", 503)
        .with("github.com", client::failed_connection());
    let sites = Site::query().count().await?;

    app.tick("check-sites").await?;

    http.assert_sent_count(sites as usize);
    app.assert_database_count("site_checks", sites).await;
    assert_eq!(latest_status("https://xcloud.host").await?, Some(503));
    assert_eq!(latest_status("https://github.com").await?, None);
    assert_eq!(latest_status("https://laravel.com").await?, Some(200));

    Ok(())
}

#[laravel::test]
async fn checking_sites_never_requests_a_private_address(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    create!(Site {
        url: "http://127.0.0.1:8000"
    })
    .await?;

    app.tick("check-sites").await?;

    http.assert_not_sent(|request| request.url().contains("127.0.0.1"));
    assert_eq!(latest_status("http://127.0.0.1:8000").await?, None);

    Ok(())
}

#[laravel::test]
async fn checking_sites_removes_checks_older_than_a_day(app: Application) -> laravel::Result<()> {
    let _http = client::fake();
    let old = create!(SiteCheck {
        url: "https://xcloud.host",
        status: 200,
        response_ms: 100,
        created_at: laravel::now().minus(25.hours()),
    })
    .await?;
    let recent = create!(SiteCheck {
        url: "https://xcloud.host",
        status: 200,
        response_ms: 100,
        created_at: laravel::now().minus(23.hours()),
    })
    .await?;

    app.tick("check-sites").await?;

    assert!(SiteCheck::find(old.id).await?.is_none());
    assert!(SiteCheck::find(recent.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn the_wall_shows_each_sites_last_twenty_checks_oldest_first(app: Application) -> laravel::Result<()> {
    let sites = Site::query().order_by(Site::id).get().await?;

    for response_ms in 1..=21_i64 {
        for site in &sites {
            create!(SiteCheck {
                url: &site.url,
                status: 200,
                response_ms
            })
            .await?;
        }
    }

    app.get("/uptime")
        .await
        .assert_inertia()
        .component("Uptime")
        .has_count("sites", sites.len())
        .equals("sites.0.id", sites[0].id)
        .equals("sites.0.url", &sites[0].url)
        .has_count("sites.0.checks", 20)
        .equals("sites.0.checks.0.response_ms", 2)
        .equals("sites.0.checks.19.response_ms", 21);

    Ok(())
}

async fn latest_status(url: &str) -> laravel::Result<Option<i32>> {
    let check = SiteCheck::query()
        .filter(SiteCheck::url.eq(url))
        .order_by(SiteCheck::id.desc())
        .first_or_fail()
        .await?;

    Ok(check.status)
}
