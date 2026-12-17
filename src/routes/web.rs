use laravel::prelude::*;

use crate::routes::admin;

pub fn routes(route: &mut Router) {
    route.redirect("/", "/admin");

    admin::routes(route);

    route.fallback(async || laravel::abort(404));
}
