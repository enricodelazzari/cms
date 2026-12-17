use laravel::prelude::*;

use crate::http::handlers::{site_preview, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.get("/_site", site_preview::index);
    route.get("/_site/{*path}", site_preview::show);

    route.fallback(async || laravel::abort(404));
}
