use laravel::inertia::{self, Page, props};

use crate::models::{Site, SiteCheck};
use crate::services::perf;

pub async fn show() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Performance",
        props! {
            latency => perf::snapshot(),
            process => perf::process_stats(),
            uptime_secs => perf::uptime_secs(),
            checks => SiteCheck::query().count().await?,
            sites => Site::query().count().await?,
        },
    ))
}
