use app::models::{Incident, Site};
use app::workflows::IncidentWorkflow;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::workflow;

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
    run.advance().await.assert_completed().assert_step_not_ran("open incident");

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
    let down = Site::query().filter(Site::url.eq("https://xcloud.host")).first_or_fail().await?;

    app.tick("check-sites").await?;

    workflows.assert_started_times::<IncidentWorkflow>(1);
    workflows.assert_started_where::<IncidentWorkflow>(|run| run.site_id == down.id);

    Ok(())
}
