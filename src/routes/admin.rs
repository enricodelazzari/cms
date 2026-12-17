use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::admin::{
    api_tokens, builds, dashboard, media, menus, pages, posts, session, settings, terms,
};

pub fn routes(route: &mut Router) {
    route.prefix("/admin").group(|route| {
        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/login", session::create);
            route.post("/login", session::store);
        });

        route.middleware(Authenticate).group(|route| {
            route.post("/logout", session::destroy);
            route.get("/", dashboard::show);
            resource!(posts);
            route.get("/posts/{post}/preview", posts::preview::show);
            resource!(pages);
            resource!(terms);
            resource!(menus);
            resource!(media);
            resource!(settings).single();
            resource!(builds);
            resource!(api_tokens);
        });
    });
}
