use laravel::prelude::*;

use crate::http::handlers::{live, performance, sites, status, test_page, uptime, welcome};
use laravel::http::middleware::{CacheHeaders, PreventRequestForgery, Throttle};
use laravel::session::StartSession;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/test", test_page::show);
    // These read a day of checks per request, so cap how often one client can ask.
    route
        .middleware(Throttle::per_minute(60).bucket("dashboards"))
        .group(|route| {
            route.get("/uptime", uptime::index);
            route.get("/performance", performance::show);
        });
    route.get("/uptime/live", live::stream);
    route
        .middleware(Throttle::per_minute(10).bucket("sites-write"))
        .group(|route| {
            route.post("/sites", sites::store);
            route.delete("/sites/{site}", sites::destroy);
        });
    // No session, so the response sets no cookie and can be cached publicly.
    route
        .get("/sites/{site}/badge.svg", status::badge)
        .without_middleware::<StartSession>()
        .without_middleware::<PreventRequestForgery>()
        .middleware(Throttle::per_minute(120).bucket("badges"))
        .middleware(CacheHeaders::new().public().max_age(30.seconds()).etag());

    route.fallback(async || laravel::abort(404));
}
