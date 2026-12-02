use laravel::db;
use laravel::inertia::{self, Page, props};

pub async fn show() -> laravel::Result<Page> {
    let users = db::table("users").count().await?;

    Ok(inertia::render(
        "Test",
        props! {
            laravelVersion => laravel::VERSION,
            serverTime => laravel::now().timestamp(),
            userCount => users,
        },
    ))
}
