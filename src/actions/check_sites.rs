use std::time::Instant;

use laravel::model::create;
use laravel::prelude::*;
use laravel::task;

use crate::models::{Health, Site, SiteCheck};
use crate::services::{LiveFeed, RoundFinished, SiteClient};
use crate::workflows::IncidentWorkflow;

const CONCURRENCY: usize = 10;
const BODY_LIMIT: usize = 1024 * 1024;

pub async fn check_sites(client: Inject<SiteClient>, feed: Inject<LiveFeed>) -> laravel::Result<()> {
    let sites = Site::all().await?;

    let results = task::map(sites, CONCURRENCY, async |site| {
        let (status, response_ms, keyword_found) = check(&client, &site.url, site.keyword.as_deref()).await;

        Ok::<_, laravel::Error>((site, status, response_ms, keyword_found))
    })
    .await?;

    let sites = results.len();
    let mut down = 0;

    for (site, status, response_ms, keyword_found) in results {
        let check = create!(SiteCheck {
            url: site.url.clone(),
            status,
            response_ms,
            keyword_found
        })
        .await?;

        if check.health(site.expected_status) == Health::Down {
            down += 1;
            // The run's unique key keeps one tracker per site while an outage is open.
            IncidentWorkflow { site_id: site.id }
                .start()
                .unique(format!("incidents.{}", site.id))
                .await?;
        }
    }

    let cutoff = laravel::now().minus(24.hours()).timestamp();

    SiteCheck::query()
        .filter(SiteCheck::created_at.lt(cutoff))
        .delete()
        .await?;

    feed.publish(RoundFinished {
        finished_at: laravel::now().timestamp(),
        sites,
        down,
    });

    Ok(())
}

/// Checks one site now and stores the result.
pub async fn record_check(client: &SiteClient, site: &Site) -> laravel::Result<SiteCheck> {
    let (status, response_ms, keyword_found) = check(client, &site.url, site.keyword.as_deref()).await;

    create!(SiteCheck {
        url: site.url.clone(),
        status,
        response_ms,
        keyword_found
    })
    .await
}

/// Returns no status when the site can't be reached. A keyword switches the check from HEAD to a capped GET.
async fn check(client: &SiteClient, url: &str, keyword: Option<&str>) -> (Option<i32>, i64, Option<bool>) {
    let started = Instant::now();
    let result = match keyword {
        Some(keyword) => client.get_limited(url, BODY_LIMIT).await.map(|(status, body)| {
            let found = String::from_utf8_lossy(&body).contains(keyword);

            (status, Some(found))
        }),
        None => client
            .head(url)
            .await
            .map(|response| (response.status().as_u16(), None)),
    };
    let response_ms = started.elapsed().as_millis() as i64;

    match result {
        Ok((status, keyword_found)) => (Some(status.into()), response_ms, keyword_found),
        Err(error) => {
            tracing::warn!(url, %error, "Site check failed");

            (None, response_ms, None)
        }
    }
}
