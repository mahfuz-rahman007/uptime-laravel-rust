use laravel::prelude::*;

use crate::http::handlers::{sites, test_page, uptime, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/test", test_page::show);
    route.get("/uptime", uptime::index);
    route.post("/sites", sites::store);
    route.delete("/sites/{site}", sites::destroy);

    route.fallback(async || laravel::abort(404));
}
