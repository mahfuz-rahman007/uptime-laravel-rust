use laravel::testing::prelude::*;

#[laravel::test]
async fn the_performance_page_renders_its_stats(app: Application) {
    app.get("/").await.assert_ok();

    app.get("/performance")
        .await
        .assert_inertia()
        .component("Performance")
        .satisfies("latency.requests", |requests: u64| requests >= 1)
        .has("latency.p99_us")
        .has("uptime_secs")
        .has("checks")
        .has("sites");
}
