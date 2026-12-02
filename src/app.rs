use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::{inertia, model};

use crate::actions::check_sites;
use crate::http::middleware::{HandleInertiaRequests, example_middleware, record_latency};
use crate::models::User;
use crate::routes;
use crate::services::{LiveFeed, SiteClient, perf};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_services(|app| {
            app.instance(SiteClient::new());
            app.instance(LiveFeed::new());
            perf::init();
        })
        .with_ticks(|ticks, _| {
            // ponytail: one local server, use the scheduler with on_one_runner if this runs on several...
            ticks
                .every(30.seconds(), check_sites)
                .name("check-sites")
                .immediately()
                .when(|host| host.is_server());
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.prepend(record_latency)
                    .append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
            middleware.api(|api| {
                api.append(Throttle::per_minute(60).bucket("api"));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
