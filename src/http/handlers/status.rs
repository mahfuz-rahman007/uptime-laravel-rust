use laravel::http::header;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::uptime::{last_day, site_checks};
use crate::models::{Health, Incident, Site};

#[derive(Serialize)]
pub struct SiteStatus {
    id: i64,
    url: String,
    health: Option<Health>,
    uptime_24h: Option<f64>,
    p95_ms: Option<i64>,
    open_incident: bool,
}

pub async fn sites() -> laravel::Result<Json<Vec<SiteStatus>>> {
    let sites = Site::query().order_by(Site::id).get().await?;
    let window = last_day(None).await?;
    let open = Incident::query().filter(Incident::resolved_at.is_null()).get().await?;

    let statuses = sites
        .iter()
        .map(|site| {
            let (checks, stats) = site_checks(site, &window);

            SiteStatus {
                id: site.id,
                url: site.url.clone(),
                health: checks.last().map(|check| check.health(site.expected_status)),
                uptime_24h: stats.uptime_pct,
                p95_ms: stats.p95_ms,
                open_incident: open.iter().any(|incident| incident.site_id == site.id),
            }
        })
        .collect();

    Ok(Json(statuses))
}

pub async fn badge(site: Site) -> laravel::Result<Response> {
    let window = last_day(Some(&site.url)).await?;
    let (checks, stats) = site_checks(&site, &window);
    let health = checks.last().map(|check| check.health(site.expected_status));

    let (value, color) = match (health, stats.uptime_pct) {
        (None, _) | (_, None) => ("unknown".to_owned(), "#9f9f9f"),
        (Some(Health::Down), _) => ("down".to_owned(), "#e05d44"),
        (Some(Health::Degraded), Some(pct)) => (format!("{pct:.1}%"), "#dfb317"),
        (Some(Health::Up), Some(pct)) => (format!("{pct:.1}%"), "#4c1"),
    };

    Ok(([(header::CONTENT_TYPE, "image/svg+xml")], svg("uptime", &value, color)).into_response())
}

fn svg(label: &str, value: &str, color: &str) -> String {
    // Approximate text width: no font metrics available without a dependency.
    let width = |text: &str| text.chars().count() * 7 + 10;
    let (label_w, value_w) = (width(label), width(value));
    let (label, value) = (escape(label), escape(value));
    let total = label_w + value_w;

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total}" height="20" role="img" aria-label="{label}: {value}"><rect width="{label_w}" height="20" fill="#555"/><rect x="{label_w}" width="{value_w}" height="20" fill="{color}"/><g fill="#fff" font-family="Verdana,DejaVu Sans,sans-serif" font-size="11" text-anchor="middle"><text x="{lx}" y="14">{label}</text><text x="{vx}" y="14">{value}</text></g></svg>"##,
        lx = label_w / 2,
        vx = label_w + value_w / 2,
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
