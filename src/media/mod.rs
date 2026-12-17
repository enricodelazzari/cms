//! Media library (images and files) backed by spatie-laravel-medialibrary.
//!
//! WordPress keeps one site-wide library that isn't tied to a post, so every file belongs to a
//! single virtual owner (`site` #1) in the `library` collection. Posts reference media by id
//! (`featured_media_id`, Markdown URLs), which keeps media alive when a post is deleted and needs
//! no owner table.
//!
//! Originals and conversions live on the default disk (`FILESYSTEM_DISK`) under the package's
//! UUID keys; the static build publishes them at stable, site-relative paths:
//! `/media/{id}/{file_name}` and `/media/{id}/conversions/{stem}-{conversion}.{ext}`.
//!
//! CONTRACT (owned by the media task): other modules call only the items below.

mod files;
mod remote;

use base64::Engine;
use laravel::container::{Inject, Registrar};
use laravel::http::client;
use laravel::stream::TryStreamExt;
use serde::Serialize;
use serde_json::{Value, json};
use spatie_medialibrary::{
    Collection, Config, Conversion, Error, Fit, ImageProcessor, Media, MediaLibrary, MediaRecord, ModelRef,
    OutputFormat, RasterProcessor,
};
use std::collections::BTreeMap;

pub use files::ACCEPTED_MIME_TYPES;

/// Largest file accepted from uploads, base64 payloads and remote URLs.
pub const MAX_FILE_SIZE: u64 = 20 * 1024 * 1024;

const OWNER_KIND: &str = "site";
const OWNER_ID: i64 = 1;
const COLLECTION: &str = "library";

#[derive(Clone, Debug, Serialize)]
pub struct MediaItem {
    pub id: i64,
    pub file_name: String,
    pub mime_type: String,
    pub size: u64,
    pub alt: Option<String>,
    /// Site-relative URL where the file is published, e.g. "/media/12/photo.jpg".
    pub url: String,
    /// Conversion name ("thumb", "large", ...) to its site-relative URL.
    pub conversions: BTreeMap<String, String>,
}

/// A file the static generator must publish, at a site-relative path.
pub struct ExportFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Register the configured `MediaLibrary`, replacing the package's default instance.
pub fn register(app: &mut Registrar) {
    app.singleton(|app| async move {
        let mut library = MediaLibrary::new();
        library.config = Config {
            disk: app.config().filesystems.default.clone(),
            max_file_size: MAX_FILE_SIZE,
            ..app.config().section::<Config>().clone()
        };
        library
            .image_processor(SiteImages)
            .register_collection(OWNER_KIND, library_collection());
        Ok(library)
    });
}

fn library_collection() -> Collection {
    let image = |name: &str| {
        Conversion::new(name)
            .format(OutputFormat::Webp)
            .quality(82)
            .non_queued()
            .non_optimized()
    };
    Collection::new(COLLECTION)
        .accepts_mime_types(ACCEPTED_MIME_TYPES)
        .conversion(image("thumb").fit(Fit::Crop, 400, 300))
        .conversion(image("medium").fit(Fit::Max, 1024, 16_384))
        .conversion(image("large").fit(Fit::Max, 1920, 16_384))
}

/// Converts what the in-process encoder can decode; GIF, WebP and AVIF sources need
/// ImageMagick 7, and SVG and PDF files are published without derivatives.
struct SiteImages;

impl ImageProcessor for SiteImages {
    fn supports(&self, mime: &str) -> bool {
        match mime {
            "image/jpeg" | "image/png" => true,
            "image/gif" | "image/webp" | "image/avif" => files::has_imagemagick(),
            _ => false,
        }
    }

    fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> spatie_medialibrary::Result<Vec<u8>> {
        RasterProcessor.convert(input, mime, conversion)
    }
}

async fn library() -> laravel::Result<Inject<MediaLibrary>> {
    laravel::resolve::<MediaLibrary>().await
}

fn owner() -> ModelRef {
    ModelRef::new(OWNER_KIND, OWNER_ID)
}

fn in_library(media: &Media) -> bool {
    media.owner == owner() && media.collection_name == COLLECTION
}

async fn find_media(library: &MediaLibrary, id: i64) -> laravel::Result<Option<Media>> {
    match library.find(id).await {
        Ok(media) if in_library(&media) => Ok(Some(media)),
        Ok(_) | Err(Error::NotFound(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub async fn store(bytes: Vec<u8>, file_name: &str, alt: Option<String>) -> laravel::Result<MediaItem> {
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(too_big());
    }
    let mime = files::accepted_mime(&bytes)?;
    let library = library().await?;
    let properties = match alt.filter(|alt| !alt.trim().is_empty()) {
        Some(alt) => json!({ "alt": alt }),
        None => json!({}),
    };
    let media = library
        .add_media_from_bytes(&owner(), files::safe_file_name(file_name, mime), bytes)
        .with_custom_properties(properties)
        .to_media_collection(COLLECTION, None)
        .await?;
    Ok(item(&library.find(media.id).await?))
}

/// Store a base64 payload (plain or a `data:` URI), as sent by MCP clients.
pub async fn store_base64(data: &str, file_name: &str, alt: Option<String>) -> laravel::Result<MediaItem> {
    let encoded = match data.split_once(";base64,") {
        Some((prefix, encoded)) if prefix.starts_with("data:") => encoded,
        _ => data,
    };
    let encoded: String = encoded.split_ascii_whitespace().collect();
    if encoded.len() as u64 / 4 * 3 > MAX_FILE_SIZE {
        return Err(too_big());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| laravel::Error::msg(format!("invalid base64 data: {error}")))?;
    store(bytes, file_name, alt).await
}

/// Download a remote file and add it to the library.
pub async fn store_from_url(url: &str, alt: Option<String>) -> laravel::Result<MediaItem> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(laravel::Error::msg("only http(s) URLs can be imported"));
    }
    let host = laravel::http::client::reqwest::Url::parse(url)
        .map_err(|error| laravel::Error::msg(format!("invalid URL: {error}")))?
        .host_str()
        .map(str::to_owned)
        .unwrap_or_default();
    if host.is_empty() || remote::is_private_literal(&host) {
        return Err(laravel::Error::msg("only public hosts can be imported from"));
    }
    let response = client::get(url)
        .configure_transport(remote::guard)
        .ensure_successful()
        .stream()
        .await?;
    let content_type = response
        .header("content-type")
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !ACCEPTED_MIME_TYPES.contains(&content_type.as_str()) {
        return Err(laravel::Error::msg(format!(
            "unsupported content type {content_type:?}; accepted: {}",
            ACCEPTED_MIME_TYPES.join(", ")
        )));
    }
    let declared = response
        .header("content-length")
        .and_then(|value| value.parse::<u64>().ok());
    if declared.is_some_and(|length| length > MAX_FILE_SIZE) {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    let mut chunks = response.chunks();
    while let Some(chunk) = chunks.try_next().await? {
        if (bytes.len() + chunk.len()) as u64 > MAX_FILE_SIZE {
            return Err(too_big());
        }
        bytes.extend_from_slice(&chunk);
    }
    store(bytes, &files::name_from_url(url), alt).await
}

pub async fn find(id: i64) -> laravel::Result<Option<MediaItem>> {
    let library = library().await?;
    Ok(find_media(&library, id).await?.as_ref().map(item))
}

/// Newest first; `page` starts at 1.
pub async fn list(page: u32, per_page: u32) -> laravel::Result<Vec<MediaItem>> {
    let rows = library_query()
        .order_by(MediaRecord::id.desc())
        .for_page(page.max(1).into(), per_page.clamp(1, 100).into())
        .get()
        .await?;
    Ok(rows.iter().map(|row| item(&row.data)).collect())
}

/// Set or clear (`None` or blank) the alt text.
pub async fn update_alt(id: i64, alt: Option<String>) -> laravel::Result<Option<MediaItem>> {
    let library = library().await?;
    let Some(mut media) = find_media(&library, id).await? else {
        return Ok(None);
    };
    match alt.filter(|alt| !alt.trim().is_empty()) {
        Some(alt) => media.set_custom_property("alt", Value::String(alt))?,
        None => media.forget_custom_property("alt"),
    }
    library.save(&mut media).await?;
    Ok(Some(item(&media)))
}

/// Remove the row now; the package deletes the files through its `media` queue job.
pub async fn delete(id: i64) -> laravel::Result<bool> {
    let library = library().await?;
    if find_media(&library, id).await?.is_none() {
        return Ok(false);
    }
    library.delete_media(id).await?;
    Ok(true)
}

/// Every original and conversion file, for the static build.
pub async fn export_files() -> laravel::Result<Vec<ExportFile>> {
    let library = library().await?;
    let rows = library_query().order_by(MediaRecord::id.asc()).get().await?;
    let mut exports = Vec::new();
    for media in rows.iter().map(|row| &row.data) {
        let item = item(media);
        exports.push(ExportFile {
            path: item.url,
            bytes: library.download(media, "").await?.bytes,
        });
        for (name, path) in item.conversions {
            exports.push(ExportFile {
                path,
                bytes: library.download(media, &name).await?.bytes,
            });
        }
    }
    Ok(exports)
}

fn library_query() -> laravel::db::Builder<MediaRecord> {
    MediaRecord::query()
        .filter(MediaRecord::owner_kind.eq(OWNER_KIND))
        .filter(MediaRecord::owner_id.eq(OWNER_ID.to_string()))
        .filter(MediaRecord::collection_name.eq(COLLECTION))
}

fn item(media: &Media) -> MediaItem {
    let base = format!("/media/{}", media.id);
    MediaItem {
        id: media.id,
        file_name: media.file_name.clone(),
        mime_type: media.mime_type.clone(),
        size: media.size,
        alt: media
            .get_custom_property("alt")
            .and_then(Value::as_str)
            .map(str::to_owned),
        url: format!("{base}/{}", media.file_name),
        conversions: media
            .generated_conversions
            .iter()
            .map(|(name, path)| {
                let file = path.rsplit('/').next().unwrap_or(path);
                (name.clone(), format!("{base}/conversions/{file}"))
            })
            .collect(),
    }
}

fn too_big() -> laravel::Error {
    laravel::Error::msg(format!("file exceeds the {} MB limit", MAX_FILE_SIZE / 1024 / 1024))
}
