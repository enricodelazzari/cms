//! Media library (images and files) backed by spatie-laravel-medialibrary.
//!
//! CONTRACT (owned by the media task): other modules call only the items below.

use serde::Serialize;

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
    pub conversions: std::collections::BTreeMap<String, String>,
}

/// A file the static generator must publish, at a site-relative path.
pub struct ExportFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

pub async fn store(bytes: Vec<u8>, file_name: &str, alt: Option<String>) -> laravel::Result<MediaItem> {
    let _ = (bytes, file_name, alt);
    Err(laravel::Error::msg("media::store is not implemented yet"))
}

pub async fn find(id: i64) -> laravel::Result<Option<MediaItem>> {
    let _ = id;
    Ok(None)
}

pub async fn list(page: u32, per_page: u32) -> laravel::Result<Vec<MediaItem>> {
    let _ = (page, per_page);
    Ok(Vec::new())
}

pub async fn delete(id: i64) -> laravel::Result<bool> {
    let _ = id;
    Ok(false)
}

/// Every original and conversion file, for the static build.
pub async fn export_files() -> laravel::Result<Vec<ExportFile>> {
    Ok(Vec::new())
}

/// Changes a media item's alt text. Returns `None` when the item doesn't exist.
pub async fn update_alt(id: i64, alt: Option<String>) -> laravel::Result<Option<MediaItem>> {
    let _ = (id, alt);
    Err(laravel::Error::msg("media::update_alt is not implemented yet"))
}
