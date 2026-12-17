use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};

use crate::models::{Build, BuildStatus};
use crate::publishing;

/// Runs a build queued by `publishing::dispatch_build`, waiting its turn while another build runs.
#[derive(Queueable)]
pub struct BuildSite {
    pub build: Build,
}

#[job(name = "publishing.build-site", retry_for = 1.hours(), timeout = 30.minutes())]
impl BuildSite {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        if self.build.status != BuildStatus::Pending {
            attempt.delete();
            return Ok(());
        }

        if publishing::run(self.build).await?.is_none() {
            attempt.release(15.seconds());
        }
        Ok(())
    }
}
