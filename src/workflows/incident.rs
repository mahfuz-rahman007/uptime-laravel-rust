use laravel::model::create;
use laravel::prelude::*;
use laravel::queue::Queueable;
use laravel::workflow::{Run, workflow};

use crate::actions::record_check;
use crate::models::{Health, Incident, Site};
use crate::services::SiteClient;

const CONFIRM_RECHECKS: u32 = 2;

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

        for attempt in 1.. {
            run.sleep(30.seconds()).await?;

            if run.step(format!("recheck {attempt}"), self.recheck(&client)).await?.is_none() {
                break;
            }
        }

        run.step("resolve incident", self.resolve(incident)).await
    }
}

impl IncidentWorkflow {
    /// Returns why the site is down, or nothing when it is up (or deleted).
    async fn recheck(&self, client: &SiteClient) -> laravel::Result<Option<String>> {
        let Some(site) = Site::find(self.site_id).await? else {
            return Ok(None);
        };
        let check = record_check(client, &site).await?;

        Ok((check.health(site.expected_status) == Health::Down).then(|| match check.status {
            Some(status) => format!("HTTP {status}"),
            None => "No response".to_string(),
        }))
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

    async fn resolve(&self, id: i64) -> laravel::Result<()> {
        Incident::find_or_fail(id).await?.update().resolved_at(laravel::now()).await?;

        Ok(())
    }
}
