use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Health, Site, SiteCheck, Stats};

const HISTORY: usize = 20;

#[derive(Serialize)]
struct CheckView<'a> {
    #[serde(flatten)]
    check: &'a SiteCheck,
    health: Health,
    cert_days: Option<i64>,
}

#[derive(Serialize)]
struct Tile<'a> {
    id: i64,
    url: &'a str,
    expected_status: Option<i32>,
    keyword: Option<&'a str>,
    stats: Stats,
    checks: Vec<CheckView<'a>>,
}

pub async fn index() -> laravel::Result<Page> {
    let sites = Site::query().order_by(Site::id).get().await?;

    let cutoff = laravel::now().minus(24.hours()).timestamp();
    let window = SiteCheck::query()
        .filter(SiteCheck::created_at.ge(cutoff))
        .order_by(SiteCheck::id)
        .get()
        .await?;

    let tiles: Vec<_> = sites
        .iter()
        .map(|site| {
            let checks: Vec<_> = window.iter().filter(|check| check.url == site.url).collect();
            let stats = Stats::from_checks(
                checks
                    .iter()
                    .map(|check| (check.health(site.expected_status), check.status.map(|_| check.response_ms))),
            );

            Tile {
                id: site.id,
                url: &site.url,
                expected_status: site.expected_status,
                keyword: site.keyword.as_deref(),
                stats,
                checks: checks[checks.len().saturating_sub(HISTORY)..]
                    .iter()
                    .map(|check| CheckView {
                        check,
                        health: check.health(site.expected_status),
                        cert_days: check.cert_days_left(),
                    })
                    .collect(),
            }
        })
        .collect();

    Ok(inertia::render("Uptime", props! { sites => &tiles }))
}
