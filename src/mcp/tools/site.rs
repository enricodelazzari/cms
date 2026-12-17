use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use spatie_activitylog::{Activity, ModelKey};

use super::{Check, ToolError, ToolResult, nullable};
use crate::mcp::audit::{Entry, diff};
use crate::models::{Build, Menu, Post, PostKind, PostStatus, SiteSettings, Taxonomy, Term, User};

/// Get the site's settings, content counts, menus, last build and the guide to writing
/// content for this CMS. Call this first in a new conversation.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSiteInfo {}

pub async fn get_site_info(user: &User, _: GetSiteInfo) -> ToolResult {
    let settings = SiteSettings::load().await?;
    let count = async |kind: PostKind, status: PostStatus| -> laravel::Result<i64> {
        Ok(Post::query()
            .filter(Post::kind.eq(kind))
            .filter(Post::status.eq(status))
            .count()
            .await? as i64)
    };
    let terms = async |taxonomy: Taxonomy| -> laravel::Result<i64> {
        Ok(Term::query().filter(Term::taxonomy.eq(taxonomy)).count().await? as i64)
    };
    let menus = Menu::query().pluck(Menu::location).await?;
    let last_build = Build::query().order_by(Build::id.desc()).first().await?;

    Ok(json!({
        "settings": settings,
        "counts": {
            "posts": { "published": count(PostKind::Post, PostStatus::Published).await?, "draft": count(PostKind::Post, PostStatus::Draft).await? },
            "pages": { "published": count(PostKind::Page, PostStatus::Published).await?, "draft": count(PostKind::Page, PostStatus::Draft).await? },
            "categories": terms(Taxonomy::Category).await?,
            "tags": terms(Taxonomy::Tag).await?,
        },
        "menu_locations": menus,
        "last_build": last_build.map(|build| json!({
            "id": build.id,
            "status": build.status,
            "deploy": build.deploy,
            "finished_at": build.finished_at,
        })),
        "you": { "id": user.id, "name": user.name, "email": user.email },
        "guide": crate::mcp::resources::GUIDE,
    }))
}

/// Change site settings. Only the fields you pass change.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateSettings {
    /// Site name, shown in the header and `<title>`.
    title: Option<String>,
    /// Short slogan under the title.
    tagline: Option<String>,
    /// Public URL the static site is served from, e.g. `https://www.example.com`.
    base_url: Option<String>,
    /// BCP 47 language code like `en` or `it-IT`.
    language: Option<String>,
    /// Theme name.
    theme: Option<String>,
    /// Posts per page on the blog index and archives, 1-100.
    #[schemars(range(min = 1, max = 100))]
    posts_per_page: Option<u32>,
    /// Page shown at `/` instead of the latest posts; `null` for the post index.
    #[serde(default, deserialize_with = "nullable")]
    front_page_id: Option<Option<i64>>,
    /// Post URL pattern using `{year}`, `{month}`, `{day}` and `{slug}`, e.g. `/blog/{slug}/`.
    post_permalink: Option<String>,
    /// Theme-defined options, stored as-is (e.g. `{"accent_color": "#0ea5e9"}`).
    custom: Option<Map<String, Value>>,
}

const KNOWN_SETTINGS: &[&str] = &[
    "title",
    "tagline",
    "base_url",
    "language",
    "theme",
    "posts_per_page",
    "front_page_id",
    "post_permalink",
];

pub async fn update_settings(user: &User, args: UpdateSettings) -> ToolResult {
    let permalink = args.post_permalink.as_deref();
    let custom = args.custom.unwrap_or_default();
    Check::default()
        .not_blank("title", args.title.as_deref())
        .max_len("title", args.title.as_deref(), 255)
        .max_len("tagline", args.tagline.as_deref(), 500)
        .rule(
            args.base_url
                .as_deref()
                .is_none_or(|url| url.starts_with("https://") || url.starts_with("http://")),
            || "`base_url` must start with https:// or http://.".into(),
        )
        .rule(args.language.as_deref().is_none_or(is_language), || {
            "`language` must be a language code like `en` or `it-IT`.".into()
        })
        .slug("theme", args.theme.as_deref())
        .range("posts_per_page", args.posts_per_page.map(i64::from), 1, 100)
        .rule(
            permalink.is_none_or(|p| p.starts_with('/') && p.ends_with('/') && p.contains("{slug}")),
            || "`post_permalink` must start and end with `/` and contain `{slug}`.".into(),
        )
        .rule(custom.keys().all(|key| !KNOWN_SETTINGS.contains(&key.as_str())), || {
            "`custom` must not contain built-in settings; pass them as top-level fields.".into()
        })
        .done()?;
    if let Some(Some(page_id)) = args.front_page_id {
        match Post::find(page_id).await? {
            Some(page) if page.kind == PostKind::Page => {}
            _ => return Err(ToolError::not_found("page", page_id)),
        }
    }

    let mut values = Map::new();
    let mut set = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            values.insert(key.into(), value);
        }
    };
    set("title", args.title.map(|v| json!(v.trim())));
    set("tagline", args.tagline.map(Value::from));
    set("base_url", args.base_url.map(|v| json!(v.trim_end_matches('/'))));
    set("language", args.language.map(Value::from));
    set("theme", args.theme.map(Value::from));
    set("posts_per_page", args.posts_per_page.map(Value::from));
    set("front_page_id", args.front_page_id.map(|v| json!(v)));
    set("post_permalink", args.post_permalink.map(Value::from));
    values.extend(custom);

    let before = all_settings().await?;
    for (key, value) in &values {
        SiteSettings::put(key, value.clone()).await?;
    }
    let after = all_settings().await?;
    if let Some(changes) = diff(&before, &after) {
        Entry::new("updated", None, "Updated site settings")
            .changes(Some(changes))
            .log(user)
            .await?;
    }
    Ok(json!({ "settings": SiteSettings::load().await?, "custom": custom_settings(after) }))
}

/// List what has been changed in the CMS (through MCP and otherwise), newest first: who did
/// what to which post, term, menu, media item or setting, with the changed fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListActivity {
    /// How many entries, 1-100. Defaults to 20.
    #[schemars(range(min = 1, max = 100))]
    limit: Option<u32>,
    /// Only entries about this subject type: `post`, `term`, `menu`, `media` or `build`.
    subject_type: Option<String>,
    /// Only entries about this subject id (use with `subject_type`).
    subject_id: Option<i64>,
    /// Only this event, e.g. `created`, `updated`, `deleted`, `published`.
    event: Option<String>,
}

pub async fn list_activity(_: &User, args: ListActivity) -> ToolResult {
    Check::default()
        .range("limit", args.limit.map(i64::from), 1, 100)
        .done()?;
    let mut query = Activity::query();
    if let Some(subject_type) = args.subject_type {
        query = query.filter(Activity::subject_type.eq(subject_type));
    }
    if let Some(subject_id) = args.subject_id {
        query = query.filter(Activity::subject_id.eq(ModelKey::from(subject_id.to_string())));
    }
    if let Some(event) = args.event {
        query = query.filter(Activity::event.eq(event));
    }
    let items = query
        .order_by(Activity::id.desc())
        .limit(args.limit.unwrap_or(20).into())
        .get()
        .await?;
    Ok(json!({ "items": items }))
}

async fn all_settings() -> laravel::Result<Map<String, Value>> {
    Ok(crate::models::Setting::all()
        .await?
        .into_iter()
        .map(|setting| (setting.key, setting.value))
        .collect())
}

fn custom_settings(mut all: Map<String, Value>) -> Map<String, Value> {
    all.retain(|key, _| !KNOWN_SETTINGS.contains(&key.as_str()));
    all
}

fn is_language(code: &str) -> bool {
    let mut parts = code.split('-');
    let primary = parts.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && primary.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|part| (2..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric()))
}
