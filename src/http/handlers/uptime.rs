use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{Health, Site, SiteCheck};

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
    checks: Vec<CheckView<'a>>,
}

pub async fn index() -> laravel::Result<Page> {
    let sites = Site::query().order_by(Site::id).get().await?;

    let recent = SiteCheck::query()
        .order_by(SiteCheck::id.desc())
        .limit((sites.len() * HISTORY) as u64)
        .get()
        .await?;

    let tiles: Vec<_> = sites
        .iter()
        .map(|site| Tile {
            id: site.id,
            url: &site.url,
            expected_status: site.expected_status,
            keyword: site.keyword.as_deref(),
            checks: recent
                .iter()
                .rev()
                .filter(|check| check.url == site.url)
                .map(|check| CheckView {
                    check,
                    health: check.health(site.expected_status),
                    cert_days: check.cert_days_left(),
                })
                .collect(),
        })
        .collect();

    Ok(inertia::render("Uptime", props! { sites => &tiles }))
}
