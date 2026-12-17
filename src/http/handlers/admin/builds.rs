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

pub async fn store(Valid(form): Valid<StartBuild>) -> laravel::Result<Redirect> {
    match publishing::dispatch_build(form.deploy).await {
        Ok(build) => inertia::flash("toast", format!("Build #{} queued.", build.id))?,
        Err(error) => inertia::flash("error", format!("Could not queue the build: {error}"))?,
    }

    Ok(redirect!(index))
}
