use std::collections::BTreeMap;

use laravel::storage::{self, Disk, NotFound};
use laravel::stream::{self, StreamExt, TryStreamExt};
use sha2::{Digest, Sha256};

use super::site::SiteFiles;

/// Local disk holding the latest rendered site, served by the `/_site` preview.
pub const BUILD_DISK: &str = "site-build";
/// Where the public site is deployed: S3 in production, a local directory in development.
pub const DEPLOY_DISK: &str = "site";
/// Path → SHA-256 of every deployed file, kept on the deploy disk to make deploys incremental.
pub const MANIFEST: &str = ".cms-manifest.json";

const CONCURRENCY: usize = 8;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub uploaded: usize,
    pub deleted: usize,
    pub unchanged: usize,
}

/// Replaces the local build output with `files`, removing anything left from earlier builds.
pub async fn write_output(files: &SiteFiles) -> laravel::Result<()> {
    let disk = storage::disk(BUILD_DISK)?;
    let existing: Vec<String> = disk.all_files("").try_collect().await?;

    let stale = existing.iter().filter(|path| !files.contains_key(*path));
    concurrently(stale.map(|path| disk.delete(path)).collect()).await?;
    concurrently(
        files
            .iter()
            .map(|(path, bytes)| disk.put(path, bytes.as_slice()))
            .collect(),
    )
    .await
}

/// Uploads changed files to the deploy disk and deletes the ones that disappeared.
pub async fn sync(files: &SiteFiles) -> laravel::Result<SyncReport> {
    let disk = storage::disk(DEPLOY_DISK)?;
    let previous = manifest(&disk).await?;
    let current: BTreeMap<String, String> = files
        .iter()
        .map(|(path, bytes)| (path.clone(), hex::encode(Sha256::digest(bytes))))
        .collect();

    let changed: Vec<&String> = current
        .iter()
        .filter(|(path, hash)| previous.get(*path) != Some(*hash))
        .map(|(path, _)| path)
        .collect();
    let removed: Vec<&String> = previous.keys().filter(|path| !current.contains_key(*path)).collect();

    concurrently(
        changed
            .iter()
            .map(|path| disk.put(path, files[*path].as_slice()))
            .collect(),
    )
    .await?;
    concurrently(removed.iter().map(|path| disk.delete(path)).collect()).await?;
    disk.put(MANIFEST, serde_json::to_vec_pretty(&current)?).await?;

    Ok(SyncReport {
        uploaded: changed.len(),
        deleted: removed.len(),
        unchanged: current.len() - changed.len(),
    })
}

async fn manifest(disk: &Disk) -> laravel::Result<BTreeMap<String, String>> {
    match disk.json(MANIFEST).await {
        Err(error) if error.is::<NotFound>() => Ok(BTreeMap::new()),
        manifest => manifest,
    }
}

async fn concurrently<F>(tasks: Vec<F>) -> laravel::Result<()>
where
    F: Future<Output = laravel::Result<()>>,
{
    stream::iter(tasks).buffer_unordered(CONCURRENCY).try_collect().await
}
