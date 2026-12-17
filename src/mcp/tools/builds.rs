use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use spatie_activitylog::ModelRef;

use super::{Check, ToolError, ToolResult};
use crate::mcp::audit::Entry;
use crate::models::{Build, User};

/// Queue a build of the static site from everything that is published. With `deploy: true`
/// the result is also uploaded to the live bucket (S3). Run it after publishing changes, then
/// poll `get_build_status` with the returned id until it is `succeeded` or `failed`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BuildSite {
    /// Upload the generated site to the live bucket. Defaults to false (build only).
    #[serde(default)]
    deploy: bool,
}

pub async fn build_site(user: &User, args: BuildSite) -> ToolResult {
    let build = crate::publishing::dispatch_build(args.deploy).await?;
    Entry::new(
        "built",
        Some(ModelRef::of(&build)),
        if args.deploy {
            "Queued a build and deploy of the site"
        } else {
            "Queued a build of the site"
        },
    )
    .property("deploy", args.deploy)
    .property("status", json!(build.status))
    .log(user)
    .await?;
    Ok(json!(build))
}

/// Get one build's status, counters and log. Omit `id` for the latest build.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBuildStatus {
    /// Build id; omit for the latest.
    id: Option<i64>,
}

pub async fn get_build_status(_: &User, args: GetBuildStatus) -> ToolResult {
    let build = match args.id {
        Some(id) => Build::find(id)
            .await?
            .ok_or_else(|| ToolError::not_found("build", id))?,
        None => Build::query()
            .order_by(Build::id.desc())
            .first()
            .await?
            .ok_or_else(|| ToolError::new("The site has never been built. Call build_site."))?,
    };
    Ok(json!(build))
}

/// List recent builds, newest first (without their logs).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListBuilds {
    /// How many builds, 1-50. Defaults to 10.
    #[schemars(range(min = 1, max = 50))]
    limit: Option<u32>,
}

pub async fn list_builds(_: &User, args: ListBuilds) -> ToolResult {
    Check::default()
        .range("limit", args.limit.map(i64::from), 1, 50)
        .done()?;
    let builds = Build::query()
        .order_by(Build::id.desc())
        .limit(args.limit.unwrap_or(10).into())
        .get()
        .await?;
    let items: Vec<_> = builds
        .into_iter()
        .map(|build| {
            let mut value = json!(build);
            value.as_object_mut().map(|object| object.remove("log"));
            value
        })
        .collect();
    Ok(json!({ "items": items }))
}
