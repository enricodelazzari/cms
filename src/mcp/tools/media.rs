use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use spatie_activitylog::ModelRef;

use super::{Check, ToolError, ToolResult};
use crate::mcp::audit::Entry;
use crate::media::{self, MediaItem};
use crate::models::User;

/// List the media library (images and files), newest first, with their site URLs and
/// generated sizes (`conversions`).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMedia {
    /// 1-based page number. Defaults to 1.
    #[schemars(range(min = 1))]
    page: Option<u32>,
    /// Items per page, 1-100. Defaults to 30.
    #[schemars(range(min = 1, max = 100))]
    per_page: Option<u32>,
}

pub async fn list_media(_: &User, args: ListMedia) -> ToolResult {
    Check::default()
        .range("page", args.page.map(i64::from), 1, 100_000)
        .range("per_page", args.per_page.map(i64::from), 1, 100)
        .done()?;
    let (page, per_page) = (args.page.unwrap_or(1), args.per_page.unwrap_or(30));
    let items = media::list(page, per_page).await?;
    Ok(json!({ "items": items, "page": page, "per_page": per_page }))
}

/// Add an image or file to the media library, from base64 `data` or by downloading a public
/// `url`. Always give images a meaningful `alt` text. Use the returned `id` as a post's
/// `featured_media_id`, or its `url` in Markdown: `![alt](url)`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UploadMedia {
    /// Base64 file contents (a `data:<mime>;base64,` prefix is accepted).
    data: Option<String>,
    /// Public http(s) URL to download.
    url: Option<String>,
    /// File name with extension, e.g. `team-photo.jpg`. Required with `data`, defaults to the
    /// URL's file name.
    file_name: Option<String>,
    /// Alternative text describing the image.
    alt: Option<String>,
}

pub async fn upload_media(user: &User, args: UploadMedia) -> ToolResult {
    Check::default()
        .not_blank("file_name", args.file_name.as_deref())
        .max_len("file_name", args.file_name.as_deref(), 255)
        .max_len("alt", args.alt.as_deref(), 1000)
        .done()?;
    let stored = match (args.data, args.url) {
        (Some(data), None) => {
            let file_name = args
                .file_name
                .ok_or_else(|| ToolError::new("`file_name` is required with `data`."))?;
            media::store_base64(&data, &file_name, args.alt).await
        }
        (None, Some(url)) => media::store_from_url(&url, args.alt).await,
        _ => return Err(ToolError::new("Pass exactly one of `data` (base64) or `url`.")),
    };
    let item = stored.map_err(|error| ToolError::new(format!("Upload rejected: {error}")))?;
    Entry::new(
        "created",
        Some(subject(&item)),
        format!("Uploaded media \"{}\"", item.file_name),
    )
    .property("file_name", item.file_name.clone())
    .log(user)
    .await?;
    Ok(json!(item))
}

/// Set or replace a media item's alternative text.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateMediaAlt {
    /// Media item id.
    id: i64,
    /// New alt text; an empty string removes it.
    alt: String,
}

pub async fn update_media_alt(user: &User, args: UpdateMediaAlt) -> ToolResult {
    Check::default().max_len("alt", Some(&args.alt), 1000).done()?;
    let before = media::find(args.id)
        .await?
        .ok_or_else(|| ToolError::not_found("media item", args.id))?;
    let alt = Some(args.alt.trim().to_owned()).filter(|alt| !alt.is_empty());
    let item = media::update_alt(args.id, alt.clone())
        .await?
        .ok_or_else(|| ToolError::not_found("media item", args.id))?;
    Entry::new(
        "updated",
        Some(subject(&item)),
        format!("Updated alt text of \"{}\"", item.file_name),
    )
    .property("old", json!({ "alt": before.alt }))
    .property("attributes", json!({ "alt": alt }))
    .log(user)
    .await?;
    Ok(json!(item))
}

/// A media item id.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MediaId {
    /// Media item id.
    id: i64,
}

/// Permanently delete a media item and its generated sizes. Posts that embed it will show a
/// broken image, so check first.
pub async fn delete_media(user: &User, MediaId { id }: MediaId) -> ToolResult {
    let item = media::find(id)
        .await?
        .ok_or_else(|| ToolError::not_found("media item", id))?;
    if !media::delete(id).await? {
        return Err(ToolError::not_found("media item", id));
    }
    Entry::new(
        "deleted",
        Some(subject(&item)),
        format!("Deleted media \"{}\"", item.file_name),
    )
    .property("file_name", item.file_name)
    .log(user)
    .await?;
    Ok(json!({ "deleted": true, "id": id }))
}

fn subject(item: &MediaItem) -> ModelRef {
    ModelRef::new("media", item.id)
}
