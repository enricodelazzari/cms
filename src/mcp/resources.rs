//! Read-only MCP resources: the site overview, the writing guide, and each post as Markdown.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::mcp::protocol::{INTERNAL_ERROR, RESOURCE_NOT_FOUND, RpcError};
use crate::mcp::tools::{ToolError, posts};
use crate::models::{Post, SiteSettings, User};

pub const GUIDE: &str = include_str!("guide.md");

const SITE_URI: &str = "cms://site";
const GUIDE_URI: &str = "cms://theme/guide";
const POST_PREFIX: &str = "cms://posts/";

pub async fn list() -> Result<Value, RpcError> {
    let mut resources = vec![
        json!({
            "uri": SITE_URI,
            "name": "site",
            "title": "Site overview",
            "description": "Settings, content counts, menus and the last build.",
            "mimeType": "application/json",
        }),
        json!({
            "uri": GUIDE_URI,
            "name": "guide",
            "title": "How to write content for this site",
            "description": "Content model, Markdown conventions, SEO and publishing workflow.",
            "mimeType": "text/markdown",
        }),
    ];
    let posts = Post::query()
        .order_by(Post::updated_at.desc())
        .limit(100)
        .get()
        .await
        .map_err(internal)?;
    resources.extend(posts.iter().map(|post| {
        json!({
            "uri": format!("{POST_PREFIX}{}", post.id),
            "name": post.slug.clone().unwrap_or_else(|| post.id.to_string()),
            "title": post.title,
            "mimeType": "text/markdown",
        })
    }));
    Ok(json!({ "resources": resources }))
}

pub fn templates() -> Value {
    json!({
        "resourceTemplates": [{
            "uriTemplate": "cms://posts/{id}",
            "name": "post",
            "title": "Post or page as Markdown",
            "description": "The Markdown body with YAML front matter (title, status, terms, SEO...).",
            "mimeType": "text/markdown",
        }]
    })
}

pub async fn read(user: &User, params: Option<Value>) -> Result<Value, RpcError> {
    #[derive(Deserialize)]
    struct Params {
        uri: String,
    }
    let Params { uri } = serde_json::from_value(params.unwrap_or_default())
        .map_err(|error| RpcError::invalid_params(format!("Invalid resources/read params: {error}")))?;

    let (mime, text) = match uri.as_str() {
        SITE_URI => {
            let mut site = crate::mcp::tools::site_info(user).await.map_err(tool_error)?;
            site.as_object_mut().map(|site| site.remove("guide"));
            (
                "application/json",
                serde_json::to_string_pretty(&site).unwrap_or_default(),
            )
        }
        GUIDE_URI => ("text/markdown", GUIDE.to_owned()),
        _ => {
            let id = uri
                .strip_prefix(POST_PREFIX)
                .and_then(|id| id.parse::<i64>().ok())
                .ok_or_else(|| not_found(&uri))?;
            let post = posts::find(id).await.map_err(|_| not_found(&uri))?;
            ("text/markdown", markdown(&post).await.map_err(tool_error)?)
        }
    };
    Ok(json!({ "contents": [{ "uri": uri, "mimeType": mime, "text": text }] }))
}

/// The post as a Markdown document with JSON-valued (hence valid YAML) front matter.
pub async fn markdown(post: &Post) -> Result<String, ToolError> {
    let view = posts::view(post, &SiteSettings::load().await?, false).await?;
    let mut front = String::from("---\n");
    for key in [
        "id",
        "kind",
        "title",
        "slug",
        "status",
        "published_at",
        "permalink",
        "url",
        "excerpt",
        "parent_id",
        "template",
        "featured_media_id",
    ] {
        if !view[key].is_null() {
            front.push_str(&format!("{key}: {}\n", view[key]));
        }
    }
    for key in ["categories", "tags"] {
        let names: Vec<&Value> = view[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(|term| &term["name"])
            .collect();
        front.push_str(&format!("{key}: {}\n", json!(names)));
    }
    if view["seo"].as_object().is_some_and(|seo| !seo.is_empty()) {
        front.push_str(&format!("seo: {}\n", view["seo"]));
    }
    Ok(format!("{front}---\n\n{}\n", post.content.trim_end()))
}

fn not_found(uri: &str) -> RpcError {
    let mut error = RpcError::new(RESOURCE_NOT_FOUND, "Resource not found");
    error.data = Some(json!({ "uri": uri }));
    error
}

fn internal(error: laravel::Error) -> RpcError {
    tool_error(error.into())
}

fn tool_error(ToolError(message): ToolError) -> RpcError {
    RpcError::new(INTERNAL_ERROR, message)
}
