use std::time::Duration;

use app::models::Site;
use app::services::LiveFeed;
use laravel::http::client;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_check_round_publishes_its_summary(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("xcloud.host", 503);
    let mut rounds = app.resolve::<LiveFeed>().await.subscribe();
    let sites = Site::query().count().await?;

    app.tick("check-sites").await?;

    let round = rounds.try_recv().expect("the round was published");
    assert_eq!(round.sites as u64, sites);
    assert!(round.down >= 1, "the 503 site counts as down");
    assert!(rounds.try_recv().is_err(), "one message per round");

    Ok(())
}

#[laravel::test]
async fn a_round_with_no_listeners_still_finishes(app: Application) -> laravel::Result<()> {
    let _http = client::fake();

    app.tick("check-sites").await?;

    Ok(())
}

#[laravel::test]
async fn the_live_endpoint_stays_open_for_events(app: Application) {
    // The test client only returns once a stream ends, so an open stream (not a 404) times out.
    let opened = tokio::time::timeout(Duration::from_millis(300), app.get("/uptime/live")).await;

    assert!(opened.is_err(), "the stream stays open");
}
