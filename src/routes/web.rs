use laravel::prelude::*;

use crate::http::handlers::site_preview;
use crate::routes::admin;

pub fn routes(route: &mut Router) {
    route.redirect("/", "/admin");

    admin::routes(route);

    route.get("/_site", site_preview::index);
    route.get("/_site/{*path}", site_preview::show);

    route.fallback(async || laravel::abort(404));
}
