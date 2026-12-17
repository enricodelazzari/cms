use laravel::config::filesystems::{Filesystems, LocalDisk, S3Disk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    add_site_disks(&mut filesystems, env);

    filesystems
}

/// `site-build` holds the rendered site; `site` is where it is deployed (S3 or a local folder).
fn add_site_disks(filesystems: &mut Filesystems, env: &Env) {
    filesystems.add_disk("site-build", LocalDisk::new("storage/app/site"));

    match env.get::<String>("SITE_DISK_DRIVER").as_deref() {
        Some("s3") => filesystems.add_disk("site", site_s3_disk(env)),
        _ => filesystems.add_disk("site", LocalDisk::new("storage/app/site-deploy")),
    };
}

/// Reads `SITE_AWS_*`, falling back to the default `AWS_*` variables for anything unset or empty.
fn site_s3_disk(env: &Env) -> S3Disk {
    let var = |name: &str| env.get::<String>(name).filter(|value| !value.is_empty());
    let mut disk = S3Disk::from_env(env);

    if let Some(bucket) = var("SITE_AWS_BUCKET") {
        disk.bucket = bucket;
    }
    if let Some(region) = var("SITE_AWS_DEFAULT_REGION") {
        disk.region = region;
    }
    if let Some(prefix) = var("SITE_AWS_PREFIX") {
        disk.prefix = prefix;
    }
    if let Some(endpoint) = var("SITE_AWS_ENDPOINT") {
        disk.endpoint = Some(endpoint);
    }
    if let Some(url) = var("SITE_AWS_URL") {
        disk.public_url = Some(url);
    }
    if let Some(path_style) = var("SITE_AWS_USE_PATH_STYLE_ENDPOINT") {
        disk.path_style = path_style == "true";
    }
    if let (Some(key), Some(secret)) = (var("SITE_AWS_ACCESS_KEY_ID"), var("SITE_AWS_SECRET_ACCESS_KEY")) {
        disk = disk.credentials(key, secret);
    }

    disk
}
