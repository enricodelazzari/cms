use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::Build;
use crate::publishing;

#[laravel::input]
#[validate(authenticated)]
pub struct StartBuild {
    #[serde(default)]
    pub deploy: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let builds = Build::query().order_by(Build::id.desc()).limit(50).get().await?;

    Ok(inertia::render("Admin/Builds/Index", props! { builds }))
}

// TODO: switch to `publishing::dispatch_build` once it lands, so long builds don't block the request.
pub async fn store(Valid(form): Valid<StartBuild>) -> laravel::Result<Redirect> {
    match publishing::build(form.deploy).await {
        Ok(build) => inertia::flash("toast", format!("Build #{} finished: {:?}.", build.id, build.status))?,
        Err(error) => inertia::flash("error", format!("Build failed: {error}"))?,
    }

    Ok(redirect!(index))
}
