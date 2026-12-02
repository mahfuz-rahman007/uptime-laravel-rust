use std::time::Instant;

use laravel::model::create;
use laravel::prelude::*;
use laravel::task;

use crate::models::{Site, SiteCheck};
use crate::services::SiteClient;

const CONCURRENCY: usize = 10;
const BODY_LIMIT: usize = 1024 * 1024;

pub async fn check_sites(client: Inject<SiteClient>) -> laravel::Result<()> {
    let sites = Site::all().await?;

    let results = task::map(sites, CONCURRENCY, async |site| {
        let (status, response_ms, keyword_found) = check(&client, &site.url, site.keyword.as_deref()).await;

        Ok::<_, laravel::Error>((site.url, status, response_ms, keyword_found))
    })
    .await?;

    for (url, status, response_ms, keyword_found) in results {
        create!(SiteCheck {
            url,
            status,
            response_ms,
            keyword_found
        })
        .await?;
    }

    let cutoff = laravel::now().minus(24.hours()).timestamp();

    SiteCheck::query()
        .filter(SiteCheck::created_at.lt(cutoff))
        .delete()
        .await?;

    Ok(())
}

/// Returns no status when the site can't be reached. A keyword switches the check from HEAD to a capped GET.
async fn check(client: &SiteClient, url: &str, keyword: Option<&str>) -> (Option<i32>, i64, Option<bool>) {
    let started = Instant::now();
    let result = match keyword {
        Some(keyword) => client.get_limited(url, BODY_LIMIT).await.map(|(status, body)| {
            let found = String::from_utf8_lossy(&body).contains(keyword);

            (status, Some(found))
        }),
        None => client.head(url).await.map(|response| (response.status().as_u16(), None)),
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
