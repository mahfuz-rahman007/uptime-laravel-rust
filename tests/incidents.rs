use app::events::{SiteRecovered, SiteWentDown};
use app::listeners::alert_site_down;
use app::models::{Incident, Site, SiteCheck};
use app::notifications::{SiteDownAlert, SiteRecoveredAlert};
use app::workflows::IncidentWorkflow;
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::workflow::{self, Workflow};
use laravel::{event, notification};

async fn site() -> laravel::Result<Site> {
    create!(Site {
        url: "https://flaky.example"
    })
    .await
}

#[laravel::test]
async fn a_site_that_recovers_during_confirmation_opens_no_incident(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("flaky.example", client::sequence().push(503).push(200));
    let site = site().await?;

    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;
    run.assert_sleeping();

    app.travel(10.seconds());
    run.advance().await.assert_sleeping();

    app.travel(10.seconds());
    run.advance()
        .await
        .assert_completed()
        .assert_step_not_ran("open incident");

    assert_eq!(Incident::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_confirmed_outage_opens_an_incident_and_resolves_it_on_recovery(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "flaky.example",
        client::sequence().push(503).push(503).push(500).push(200),
    );
    let site = site().await?;

    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;
    app.travel(10.seconds());
    run.advance().await;
    app.travel(10.seconds());
    run.advance().await.assert_step_ran("open incident").assert_sleeping();

    let open = Incident::query().first_or_fail().await?;
    assert_eq!(open.site_id, site.id);
    assert_eq!(open.cause.as_deref(), Some("HTTP 503"));
    assert!(open.resolved_at.is_none());

    app.get("/uptime")
        .await
        .assert_inertia()
        .equals("incidents.0.url", "https://flaky.example")
        .equals("incidents.0.resolved_at", serde_json::Value::Null);

    app.travel(30.seconds());
    run.advance().await.assert_sleeping();
    assert!(Incident::find_or_fail(open.id).await?.resolved_at.is_none());

    app.travel(30.seconds());
    run.advance().await.assert_completed();

    let resolved = Incident::find_or_fail(open.id).await?;
    assert!(resolved.resolved_at.is_some());
    app.get("/uptime")
        .await
        .assert_inertia()
        .equals("incidents.0.duration_secs", 60);

    Ok(())
}

#[laravel::test]
async fn a_down_check_starts_a_tracker_only_for_that_site(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("xcloud.host", 503);
    let workflows = workflow::fake();
    let down = Site::query()
        .filter(Site::url.eq("https://xcloud.host"))
        .first_or_fail()
        .await?;

    app.tick("check-sites").await?;

    workflows.assert_started_times::<IncidentWorkflow>(1);
    workflows.assert_started_where::<IncidentWorkflow>(|run| run.site_id == down.id);

    Ok(())
}

#[laravel::test]
async fn an_outage_alerts_on_call_when_it_opens_and_when_it_resolves(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "flaky.example",
        client::sequence().push(503).push(503).push(500).push(200),
    );
    let notifications = notification::fake();
    let site = site().await?;

    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;
    app.travel(10.seconds());
    run.advance().await;
    app.travel(10.seconds());
    run.advance().await;

    notifications.assert_sent_times::<SiteDownAlert>(1);
    notifications.assert_not_sent::<SiteRecoveredAlert>();
    notifications.assert_sent_where::<SiteDownAlert>(|sent| {
        sent.notification().cause.as_deref() == Some("HTTP 503")
            && sent.mail().is_some_and(|mail| {
                mail.subject() == "[DOWN] https://flaky.example" && mail.has_to("oncall@example.com")
            })
    });

    app.travel(30.seconds());
    run.advance().await;
    app.travel(30.seconds());
    run.advance().await.assert_completed();

    notifications.assert_sent_times::<SiteDownAlert>(1);
    notifications.assert_sent_where::<SiteRecoveredAlert>(|sent| {
        sent.notification().downtime_secs == 60 && sent.notification().url == "https://flaky.example"
    });

    Ok(())
}

#[laravel::test]
async fn a_flap_sends_nothing(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("flaky.example", client::sequence().push(503).push(200));
    let notifications = notification::fake();
    let site = site().await?;

    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;
    app.travel(10.seconds());
    run.advance().await;
    app.travel(10.seconds());
    run.advance().await.assert_completed();

    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn opening_and_resolving_dispatch_typed_events(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "flaky.example",
        client::sequence().push(503).push(503).push(500).push(200),
    );
    let events = event::fake().only::<SiteWentDown>().only::<SiteRecovered>();
    let site = site().await?;

    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;
    app.travel(10.seconds());
    run.advance().await;
    app.travel(10.seconds());
    run.advance().await;
    let incident = Incident::query().first_or_fail().await?;

    events.assert_dispatched_where::<SiteWentDown>(|e| {
        e.site_id == site.id && e.incident_id == incident.id && e.cause.as_deref() == Some("HTTP 503")
    });
    events.assert_not_dispatched::<SiteRecovered>();

    app.travel(30.seconds());
    run.advance().await;
    app.travel(30.seconds());
    run.advance().await.assert_completed();

    events.assert_dispatched_where::<SiteRecovered>(|e| e.incident_id == incident.id && e.downtime_secs == 60);

    Ok(())
}

#[laravel::test]
async fn the_listener_emails_the_configured_on_call_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.listener(
        alert_site_down,
        SiteWentDown {
            site_id: 1,
            url: "https://x.test".into(),
            incident_id: 7,
            cause: None,
        },
    )
    .await?;

    mail.assert_queued_times::<Message>(1);

    Ok(())
}

#[laravel::test]
async fn rechecks_do_not_store_extra_checks(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "flaky.example",
        client::sequence().push(503).push(503).push(500).push(200),
    );
    let site = site().await?;
    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;

    for _ in 0..2 {
        app.travel(10.seconds());
        run.advance().await;
    }
    app.travel(30.seconds());
    run.advance().await;
    app.travel(30.seconds());
    run.advance().await.assert_completed();

    assert_eq!(SiteCheck::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_failed_run_closes_the_open_incident(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("flaky.example", client::sequence().push(503).push(503));
    let site = site().await?;
    let open = create!(Incident {
        site_id: site.id,
        started_at: laravel::now(),
    })
    .await?;

    IncidentWorkflow { site_id: site.id }
        .failed(&laravel::Error::msg("smtp down"))
        .await?;

    assert!(Incident::find_or_fail(open.id).await?.resolved_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_long_outage_slows_the_recheck_cadence(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("flaky.example", 503);
    let site = site().await?;
    let run = app.workflow(IncidentWorkflow { site_id: site.id }).await;

    for _ in 0..2 {
        app.travel(10.seconds());
        run.advance().await;
    }
    for _ in 0..20 {
        app.travel(30.seconds());
        run.advance().await;
    }

    app.travel(30.seconds());
    run.advance().await.assert_step_not_ran("recheck 21");
    app.travel(5.minutes());
    run.advance().await.assert_step_ran("recheck 21");

    Ok(())
}
