use laravel::config::Section;
use laravel::event::{Event, listener};
use laravel::notification;

use crate::config::services::Alerts;
use crate::events::{SiteRecovered, SiteWentDown};
use crate::notifications::{OnCall, SiteDownAlert, SiteRecoveredAlert};

#[listener]
pub async fn alert_site_down(event: Event<SiteWentDown>, alerts: Section<Alerts>) -> laravel::Result<()> {
    let on_call = OnCall {
        email: alerts.email.clone(),
    };

    notification::to(&on_call)
        .queue(SiteDownAlert {
            url: event.url.clone(),
            cause: event.cause.clone(),
        })
        .await?;

    Ok(())
}

#[listener]
pub async fn alert_site_recovered(event: Event<SiteRecovered>, alerts: Section<Alerts>) -> laravel::Result<()> {
    let on_call = OnCall {
        email: alerts.email.clone(),
    };

    notification::to(&on_call)
        .queue(SiteRecoveredAlert {
            url: event.url.clone(),
            downtime_secs: event.downtime_secs,
        })
        .await?;

    Ok(())
}
