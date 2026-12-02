use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{Health, Site, SiteCheck};

const HISTORY: usize = 20;

#[derive(Serialize)]
struct CheckView<'a> {
    #[serde(flatten)]
    check: &'a SiteCheck,
    health: Health,
}

#[derive(Serialize)]
struct Tile<'a> {
    id: i64,
    url: &'a str,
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
            checks: recent
                .iter()
                .rev()
                .filter(|check| check.url == site.url)
                .map(|check| CheckView { check, health: check.health() })
                .collect(),
        })
        .collect();

    Ok(inertia::render("Uptime", props! { sites => &tiles }))
}
