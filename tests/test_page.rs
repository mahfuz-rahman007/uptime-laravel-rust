use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_test_page_shows_data_from_the_server(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;

    app.get("/test")
        .await
        .assert_inertia()
        .component("Test")
        .equals("laravelVersion", laravel::VERSION)
        .equals("userCount", 1)
        .has("serverTime");

    Ok(())
}
