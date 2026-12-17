//! Static site generation and deployment.
//!
//! CONTRACT (owned by the publishing task): other modules call only the functions below.

use crate::models::{Build, Post};

/// Renders the whole site to the local build directory and, when `deploy` is true,
/// syncs it to the `site` disk (S3 in production). Records and returns a `Build` row.
pub async fn build(deploy: bool) -> laravel::Result<Build> {
    let _ = deploy;
    Err(laravel::Error::msg("publishing::build is not implemented yet"))
}

/// Renders a single post or page with the active theme, without writing anything.
pub async fn preview(post: &Post) -> laravel::Result<String> {
    let _ = post;
    Err(laravel::Error::msg("publishing::preview is not implemented yet"))
}

/// The public URL path of a post or page on the static site, e.g. "/2026/12/hello-world/".
pub async fn permalink(post: &Post) -> laravel::Result<String> {
    Ok(format!("/{}/", post.slug.as_deref().unwrap_or_default()))
}
