use laravel::prelude::*;
use laravel::storage::{self, NotFound};

use crate::models::SiteSettings;
use crate::publishing::BUILD_DISK;

const PREFIX: &str = "/_site";

pub async fn index() -> laravel::Result<Response> {
    serve("").await
}

/// Serves the last build from the `site-build` disk, rewriting absolute site URLs to stay under `/_site`.
pub async fn show(Params(path): Params<String>) -> laravel::Result<Response> {
    serve(&path).await
}

async fn serve(requested: &str) -> laravel::Result<Response> {
    if requested.split('/').any(|segment| segment == "..") {
        return Err(laravel::abort(404));
    }

    let disk = storage::disk(BUILD_DISK)?;
    for candidate in candidates(requested) {
        match disk.get(&candidate).await {
            Ok(bytes) => return respond(&candidate, bytes.to_vec(), 200).await,
            Err(error) if error.is::<NotFound>() => continue,
            Err(error) => return Err(error),
        }
    }

    match disk.get("404.html").await {
        Ok(bytes) => respond("404.html", bytes.to_vec(), 404).await,
        Err(_) => Err(laravel::abort(404)),
    }
}

fn candidates(path: &str) -> Vec<String> {
    let path = path.trim_matches('/');
    if path.is_empty() {
        return vec!["index.html".into()];
    }
    vec![path.to_owned(), format!("{path}/index.html")]
}

async fn respond(path: &str, bytes: Vec<u8>, status: u16) -> laravel::Result<Response> {
    let content_type = mime_type(path);
    let body = match content_type.starts_with("text/html") {
        true => rewrite_urls(String::from_utf8_lossy(&bytes).into_owned())
            .await?
            .into_bytes(),
        false => bytes,
    };

    Ok(body.with_status(status).with_header("content-type", content_type))
}

async fn rewrite_urls(html: String) -> laravel::Result<String> {
    let base_url = SiteSettings::load().await?.base_url;
    let base_url = base_url.trim_end_matches('/');

    Ok(html
        .replace(&format!("{base_url}/"), &format!("{PREFIX}/"))
        .replace(&format!("\"{base_url}\""), &format!("\"{PREFIX}/\"")))
}

fn mime_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}
