use std::time::Instant;

use laravel::model::create;
use laravel::prelude::*;
use laravel::task;

use crate::models::{Site, SiteCheck};
use crate::services::SiteClient;

const CONCURRENCY: usize = 10;

pub async fn check_sites(client: Inject<SiteClient>) -> laravel::Result<()> {
    let sites = Site::all().await?;

    let results = task::map(sites, CONCURRENCY, async |site| {
        let (status, response_ms) = check(&client, &site.url).await;

        Ok::<_, laravel::Error>((site.url, status, response_ms))
    })
    .await?;

    for (url, status, response_ms) in results {
        create!(SiteCheck {
            url,
            status,
            response_ms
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

/// Returns no status when the site can't be reached.
async fn check(client: &SiteClient, url: &str) -> (Option<i32>, i64) {
    let started = Instant::now();
    let response = client.head(url).await;
    let response_ms = started.elapsed().as_millis() as i64;

    match response {
        Ok(response) => (Some(response.status().as_u16().into()), response_ms),
        Err(error) => {
            tracing::warn!(url, %error, "Site check failed");

            (None, response_ms)
        }
    }
}
