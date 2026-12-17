//! Static site generation and deployment.
//!
//! CONTRACT (owned by the publishing task): other modules call only the functions below.

mod deploy;
pub mod markdown;
mod permalinks;
mod site;
mod theme;

use std::collections::HashMap;
use std::fmt::Display;

use laravel::cache;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

pub use self::deploy::{BUILD_DISK, DEPLOY_DISK, MANIFEST, SyncReport};
use self::permalinks::Permalinks;
use self::site::Site;
pub use self::theme::DEFAULT_THEME;
use crate::jobs::BuildSite;
use crate::models::{Build, BuildStatus, Post, PostKind, SiteSettings};

const BUILD_LOCK: &str = "publishing:build";

/// Renders the whole site to the local build directory and, when `deploy` is true,
/// syncs it to the `site` disk (S3 in production). Records and returns a `Build` row.
///
/// A failed build is returned as `Ok` with status `failed` and the reason in its log.
pub async fn build(deploy: bool) -> laravel::Result<Build> {
    let build = create!(Build { deploy }).await?;

    match run(build.clone()).await? {
        Some(build) => Ok(build),
        None => finish_skipped(build).await,
    }
}

/// Queues a build and returns its `pending` row right away. While a build with the same
/// `deploy` flag is still waiting in the queue, that one is returned instead of queueing another.
pub async fn dispatch_build(deploy: bool) -> laravel::Result<Build> {
    let waiting = Build::query()
        .filter(Build::status.eq(BuildStatus::Pending))
        .filter(Build::deploy.eq(deploy))
        .latest(Build::id)
        .first()
        .await?;
    if let Some(build) = waiting {
        return Ok(build);
    }

    let build = create!(Build { deploy }).await?;
    BuildSite { build: build.clone() }.dispatch().await?;

    Build::find_or_fail(build.id).await
}

/// Runs a pending build, or returns `None` without touching it while another build holds the lock.
pub async fn run(build: Build) -> laravel::Result<Option<Build>> {
    cache::lock(BUILD_LOCK, 30.minutes())?
        .get(async || execute(build.clone()).await)
        .await
}

/// Renders a single post or page with the active theme, without writing anything.
pub async fn preview(post: &Post) -> laravel::Result<String> {
    let mut post = post.clone();
    if !post.terms.is_loaded() {
        post.load(Post::terms).await?;
    }

    Site::load().await?.render_post(&post)
}

/// The public URL path of a post or page on the static site, e.g. "/2026/12/hello-world/".
pub async fn permalink(post: &Post) -> laravel::Result<String> {
    let settings = SiteSettings::load().await?;
    let pages: HashMap<i64, Post> = match (post.kind, post.parent_id) {
        (PostKind::Page, Some(_)) => Post::query()
            .filter(Post::kind.eq(PostKind::Page))
            .get()
            .await?
            .into_iter()
            .map(|page| (page.id, page))
            .collect(),
        _ => HashMap::new(),
    };

    Ok(Permalinks {
        settings: &settings,
        pages: &pages,
    }
    .post(post))
}

/// The absolute public URL of a post or page, using the `base_url` setting.
pub async fn url(post: &Post) -> laravel::Result<String> {
    let settings = SiteSettings::load().await?;
    Ok(theme::absolute_url(&settings.base_url, &permalink(post).await?))
}

async fn execute(mut build: Build) -> laravel::Result<Build> {
    let started_at: Timestamp = laravel::now().into();
    update!(build {
        status: BuildStatus::Running,
        started_at: started_at
    })
    .await?;

    let mut log = BuildLog::new(started_at);
    let outcome = generate(build.deploy, &mut log).await;
    let finished_at: Timestamp = laravel::now().into();

    match outcome {
        Ok((pages_rendered, files_uploaded)) => {
            log.line(format!("Build succeeded in {}.", log.elapsed()));
            update!(build {
                status: BuildStatus::Succeeded,
                pages_rendered: pages_rendered as i32,
                files_uploaded: files_uploaded as i32,
                log: log.text(),
                finished_at: finished_at
            })
            .await?;
        }
        Err(error) => {
            tracing::error!(build = build.id, %error, "site build failed");
            log.line(format!("Build failed: {error}"));
            update!(build {
                status: BuildStatus::Failed,
                log: log.text(),
                finished_at: finished_at
            })
            .await?;
        }
    }
    Ok(build)
}

async fn generate(deploy: bool, log: &mut BuildLog) -> laravel::Result<(usize, usize)> {
    let site = Site::load().await?;
    log.line(format!("Loaded content; using theme `{}`.", site.theme.name));

    let (files, pages) = site.render().await?;
    log.line(format!("Rendered {pages} pages ({} files).", files.len()));

    deploy::write_output(&files).await?;
    log.line(format!("Wrote the site to the `{BUILD_DISK}` disk."));

    if !deploy {
        return Ok((pages, 0));
    }
    let report = deploy::sync(&files).await?;
    log.line(format!(
        "Deployed to the `{DEPLOY_DISK}` disk: {} uploaded, {} deleted, {} unchanged.",
        report.uploaded, report.deleted, report.unchanged
    ));
    Ok((pages, report.uploaded))
}

async fn finish_skipped(mut build: Build) -> laravel::Result<Build> {
    let now: Timestamp = laravel::now().into();
    update!(build {
        status: BuildStatus::Failed,
        log: "Skipped: another build is already running.",
        started_at: now,
        finished_at: now
    })
    .await?;
    Ok(build)
}

struct BuildLog {
    started_at: Timestamp,
    lines: Vec<String>,
}

impl BuildLog {
    fn new(started_at: Timestamp) -> Self {
        Self {
            started_at,
            lines: Vec::new(),
        }
    }

    fn line(&mut self, message: impl Display) {
        let line = format!("[{}] {message}", self.elapsed());
        self.lines.push(line);
    }

    fn elapsed(&self) -> String {
        let elapsed = Timestamp::from(laravel::now()).duration_since(self.started_at);
        format!("{:.2}s", elapsed.as_secs_f64())
    }

    fn text(&self) -> String {
        self.lines.join("\n")
    }
}
