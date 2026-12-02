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

#[laravel::test]
async fn uptime_page_includes_each_checks_health(app: Application) -> laravel::Result<()> {
    let site = create!(Site {
        url: "https://health.example"
    })
    .await?;
    for (status, response_ms) in [(200, 50), (200, 1500), (500, 50)] {
        create!(SiteCheck {
            url: &site.url,
            status,
            response_ms
        })
        .await?;
    }

    let sites = Site::query().count().await? as usize;
    let page = app.get("/uptime").await.assert_inertia();
    let last = sites - 1;
    page.equals(&format!("sites.{last}.checks.0.health"), "up")
        .equals(&format!("sites.{last}.checks.1.health"), "degraded")
        .equals(&format!("sites.{last}.checks.2.health"), "down");

    Ok(())
}

#[laravel::test]
async fn a_certificate_near_expiry_degrades_and_an_expired_one_is_down(app: Application) -> laravel::Result<()> {
    let site = create!(Site {
        url: "https://cert.example"
    })
    .await?;
    for days in [30, 5, -2] {
        create!(SiteCheck {
            url: &site.url,
            status: 200,
            response_ms: 50,
            cert_expires_at: laravel::now().plus(days.days()).plus(1.hour()),
        })
        .await?;
    }

    let sites = Site::query().count().await? as usize;
    let last = sites - 1;
    app.get("/uptime")
        .await
        .assert_inertia()
        .equals(&format!("sites.{last}.checks.0.health"), "up")
        .equals(&format!("sites.{last}.checks.0.cert_days"), 30)
        .equals(&format!("sites.{last}.checks.1.health"), "degraded")
        .equals(&format!("sites.{last}.checks.2.health"), "down")
        .equals(&format!("sites.{last}.checks.2.cert_days"), -2);

    Ok(())
}

#[laravel::test]
async fn tiles_carry_24h_stats_and_a_site_without_checks_has_none(app: Application) -> laravel::Result<()> {
    let site = create!(Site {
        url: "https://stats.example"
    })
    .await?;
    let empty = create!(Site {
        url: "https://empty.example"
    })
    .await?;
    for (status, response_ms) in [(200, 10), (200, 20), (200, 30), (500, 40)] {
        create!(SiteCheck {
            url: &site.url,
            status,
            response_ms
        })
        .await?;
    }

    let sites = Site::query().order_by(Site::id).get().await?;
    let at = |id| sites.iter().position(|s| s.id == id).unwrap();
    let (a, b) = (at(site.id), at(empty.id));
    app.get("/uptime")
        .await
        .assert_inertia()
        .equals(&format!("sites.{a}.stats.checks"), 4)
        .equals(&format!("sites.{a}.stats.uptime_pct"), 75.0)
        .equals(&format!("sites.{a}.stats.p50_ms"), 20)
        .equals(&format!("sites.{a}.stats.p99_ms"), 40)
        .equals(&format!("sites.{b}.stats.checks"), 0)
        .missing(&format!("sites.{b}.checks.0"));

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

#[laravel::test]
async fn a_missing_keyword_or_wrong_status_makes_a_site_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("keyword.example", client::response().body("hello world"))
        .with("status.example", 200);
    create!(Site {
        url: "https://keyword.example",
        keyword: "goodbye"
    })
    .await?;
    create!(Site {
        url: "https://status.example",
        expected_status: 201
    })
    .await?;
    let sites = Site::query().count().await? as usize;

    app.tick("check-sites").await?;

    app.get("/uptime")
        .await
        .assert_inertia()
        .equals(&format!("sites.{}.checks.0.health", sites - 2), "down")
        .equals(&format!("sites.{}.checks.0.health", sites - 1), "down");
    app.assert_database_has(
        "site_checks",
        json!({ "url": "https://keyword.example", "keyword_found": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_found_keyword_keeps_a_site_up(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("keyword.example", client::response().body("hello world"));
    create!(Site {
        url: "https://keyword.example",
        keyword: "world"
    })
    .await?;
    let sites = Site::query().count().await? as usize;

    app.tick("check-sites").await?;

    http.assert_sent(|request| {
        request.method() == laravel::http::Method::GET && request.url().contains("keyword.example")
    });
    app.get("/uptime")
        .await
        .assert_inertia()
        .equals(&format!("sites.{}.checks.0.health", sites - 1), "up");

    Ok(())
}

#[laravel::test]
async fn only_the_first_megabyte_of_a_body_is_searched(app: Application) -> laravel::Result<()> {
    let body = format!("{}needle", "x".repeat(1024 * 1024));
    let _http = client::fake().with("big.example", client::response().body(body));
    create!(Site {
        url: "https://big.example",
        keyword: "needle"
    })
    .await?;

    app.tick("check-sites").await?;

    app.assert_database_has(
        "site_checks",
        json!({ "url": "https://big.example", "keyword_found": false }),
    )
    .await;

    Ok(())
}
