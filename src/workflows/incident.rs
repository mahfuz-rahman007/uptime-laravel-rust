use laravel::model::create;
use laravel::prelude::*;
use laravel::queue::Queueable;
use laravel::workflow::{Run, workflow};

use crate::actions::check;
use crate::events::{SiteRecovered, SiteWentDown};
use crate::models::{Health, Incident, Site};
use crate::services::SiteClient;

const CONFIRM_RECHECKS: u32 = 2;
// Past this many rechecks the outage is long, so poll slowly to keep the replayed step history small.
const FAST_RECHECKS: u32 = 20;

#[derive(Queueable)]
pub struct IncidentWorkflow {
    pub site_id: i64,
}

#[workflow(name = "incidents.track")]
impl IncidentWorkflow {
    async fn handle(self, run: &Run, client: Inject<SiteClient>) -> laravel::Result<()> {
        let mut cause = None;

        for attempt in 1..=CONFIRM_RECHECKS {
            run.sleep(10.seconds()).await?;
            cause = run.step(format!("confirm {attempt}"), self.recheck(&client)).await?;

            if cause.is_none() {
                return Ok(());
            }
        }

        let incident = run.step("open incident", self.open(cause)).await?;
        run.step("alert down", self.alert_down(incident)).await?;

        for attempt in 1.. {
            run.sleep(if attempt > FAST_RECHECKS {
                5.minutes()
            } else {
                30.seconds()
            })
            .await?;

            if run
                .step(format!("recheck {attempt}"), self.recheck(&client))
                .await?
                .is_none()
            {
                break;
            }
        }

        run.step("resolve incident", self.resolve(incident)).await?;
        run.step("alert recovered", self.alert_recovered(incident)).await
    }

    /// A step that exhausted its retries must not leave the incident open for good.
    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        self.close_open_incidents().await
    }
}

impl IncidentWorkflow {
    /// Returns why the site is down, or nothing when it is up (or deleted).
    async fn recheck(&self, client: &SiteClient) -> laravel::Result<Option<String>> {
        let Some(site) = Site::find(self.site_id).await? else {
            return Ok(None);
        };
        // Probed without storing, so outages don't weigh extra rows into the uptime stats.
        let (status, response_ms, keyword_found) = check(client, &site.url, site.keyword.as_deref()).await;
        Ok(
            (Health::classify(status, response_ms, site.expected_status, keyword_found, None) == Health::Down).then(
                || match status {
                    Some(status) => format!("HTTP {status}"),
                    None => "No response".to_string(),
                },
            ),
        )
    }

    async fn open(&self, cause: Option<String>) -> laravel::Result<i64> {
        // A step may re-run after a crash, so reuse an incident that is already open.
        if let Some(open) = Incident::query()
            .filter(Incident::site_id.eq(self.site_id) & Incident::resolved_at.is_null())
            .first()
            .await?
        {
            return Ok(open.id);
        }

        Ok(create!(Incident {
            site_id: self.site_id,
            started_at: laravel::now(),
            cause,
        })
        .await?
        .id)
    }

    async fn alert_down(&self, id: i64) -> laravel::Result<()> {
        let incident = Incident::find_or_fail(id).await?;

        SiteWentDown {
            site_id: self.site_id,
            url: self.url().await?,
            incident_id: id,
            cause: incident.cause,
        }
        .dispatch()
        .await
    }

    async fn alert_recovered(&self, id: i64) -> laravel::Result<()> {
        let incident = Incident::find_or_fail(id).await?;
        let resolved_at = incident.resolved_at.unwrap_or_else(|| laravel::now().timestamp());

        SiteRecovered {
            site_id: self.site_id,
            url: self.url().await?,
            incident_id: id,
            downtime_secs: resolved_at.as_second() - incident.started_at.as_second(),
        }
        .dispatch()
        .await
    }

    /// The site may be deleted mid-incident, so fall back to its id.
    async fn url(&self) -> laravel::Result<String> {
        Ok(Site::find(self.site_id)
            .await?
            .map_or_else(|| format!("site #{}", self.site_id), |site| site.url))
    }

    async fn close_open_incidents(&self) -> laravel::Result<()> {
        Incident::query()
            .filter(Incident::site_id.eq(self.site_id) & Incident::resolved_at.is_null())
            .update()
            .resolved_at(laravel::now())
            .await?;

        Ok(())
    }

    async fn resolve(&self, id: i64) -> laravel::Result<()> {
        Incident::find_or_fail(id)
            .await?
            .update()
            .resolved_at(laravel::now())
            .await?;

        Ok(())
    }
}
