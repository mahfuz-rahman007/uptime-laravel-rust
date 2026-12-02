use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Health, Incident, Site, SiteCheck, Stats};

const HISTORY: usize = 20;
const RESOLVED_SHOWN: usize = 5;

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

#[derive(Serialize)]
struct IncidentView<'a> {
    id: i64,
    url: &'a str,
    cause: Option<&'a str>,
    started_at: Timestamp,
    resolved_at: Option<Timestamp>,
    duration_secs: Option<i64>,
}

/// Checks from the last 24 hours, optionally only those of one site.
pub async fn last_day(url: Option<&str>) -> laravel::Result<Vec<SiteCheck>> {
    let cutoff = laravel::now().minus(24.hours()).timestamp();
    let mut query = SiteCheck::query().filter(SiteCheck::created_at.ge(cutoff));
    if let Some(url) = url {
        query = query.filter(SiteCheck::url.eq(url));
    }

    query.order_by(SiteCheck::id).get().await
}

/// The site's checks within `window` (oldest first) and their stats.
pub fn site_checks<'a>(site: &Site, window: &'a [SiteCheck]) -> (Vec<&'a SiteCheck>, Stats) {
    let checks: Vec<_> = window.iter().filter(|check| check.url == site.url).collect();
    let stats = Stats::from_checks(checks.iter().map(|check| {
        (
            check.health(site.expected_status),
            check.status.map(|_| check.response_ms),
        )
    }));

    (checks, stats)
}

pub async fn index() -> laravel::Result<Page> {
    let sites = Site::query().order_by(Site::id).get().await?;
    let window = last_day(None).await?;

    let tiles: Vec<_> = sites
        .iter()
        .map(|site| {
            let (checks, stats) = site_checks(site, &window);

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

    let open = Incident::query()
        .filter(Incident::resolved_at.is_null())
        .oldest(Incident::started_at)
        .get()
        .await?;
    let resolved = Incident::query()
        .filter(Incident::resolved_at.is_not_null())
        .latest(Incident::resolved_at)
        .limit(RESOLVED_SHOWN as u64)
        .get()
        .await?;
    let incidents: Vec<_> = open
        .iter()
        .chain(&resolved)
        .filter_map(|incident| {
            let site = sites.iter().find(|site| site.id == incident.site_id)?;

            Some(IncidentView {
                id: incident.id,
                url: &site.url,
                cause: incident.cause.as_deref(),
                started_at: incident.started_at,
                resolved_at: incident.resolved_at,
                duration_secs: incident
                    .resolved_at
                    .map(|end| end.as_second() - incident.started_at.as_second()),
            })
        })
        .collect();

    Ok(inertia::render(
        "Uptime",
        props! { sites => &tiles, incidents => &incidents },
    ))
}
