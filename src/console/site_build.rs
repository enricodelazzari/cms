use laravel::console::{Console, command};

use crate::models::BuildStatus;
use crate::publishing;

/// Generate the static site and optionally deploy it to the `site` disk.
#[command("site:build")]
async fn site_build(
    /// Upload changed files to the `site` disk (S3 in production) after rendering.
    #[arg(long)]
    deploy: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let build = publishing::build(deploy).await?;

    console.line(build.log.as_deref().unwrap_or_default());
    if build.status != BuildStatus::Succeeded {
        console.error(format!("Build #{} failed.", build.id));
        return Ok(1);
    }

    let mut summary = format!("Build #{} rendered {} pages", build.id, build.pages_rendered);
    if deploy {
        summary.push_str(&format!(" and uploaded {} files", build.files_uploaded));
    }
    console.success(format!("{summary}."));
    Ok(0)
}
