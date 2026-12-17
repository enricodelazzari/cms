use laravel::model::update;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use spatie_activitylog::ModelRef;

use super::{Check, SLUG_PATTERN, ToolError, ToolResult, nullable, parse_timestamp};
use crate::mcp::audit::{Entry, diff};
use crate::models::{Post, PostKind, PostMeta, PostStatus, SiteSettings, Taxonomy, Term, User};

/// List posts and/or pages, newest first, with optional filters. Content is omitted (use
/// `get_post` for the Markdown body).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPosts {
    /// Only this kind; omit for both posts and pages.
    kind: Option<PostKind>,
    /// Only this status; omit for both.
    status: Option<PostStatus>,
    /// Only items in this category or tag (name or slug).
    term: Option<String>,
    /// Text to look for in the title or content.
    search: Option<String>,
    /// 1-based page number. Defaults to 1.
    #[schemars(range(min = 1))]
    page: Option<u32>,
    /// Items per page, 1-100. Defaults to 20.
    #[schemars(range(min = 1, max = 100))]
    per_page: Option<u32>,
}

pub async fn list_posts(_: &User, args: ListPosts) -> ToolResult {
    Check::default()
        .range("page", args.page.map(i64::from), 1, 100_000)
        .range("per_page", args.per_page.map(i64::from), 1, 100)
        .done()?;
    let (page, per_page) = (args.page.unwrap_or(1), args.per_page.unwrap_or(20));

    let mut query = Post::query();
    if let Some(kind) = args.kind {
        query = query.filter(Post::kind.eq(kind));
    }
    if let Some(status) = args.status {
        query = query.filter(Post::status.eq(status));
    }
    if let Some(term) = args.term.as_deref() {
        query = query.has_where(Post::terms, Term::name.eq(term) | Term::slug.eq(term));
    }
    if let Some(search) = args.search.as_deref() {
        query = query.filter(Post::title.contains(search) | Post::content.contains(search));
    }

    let total = query.clone().count().await?;
    let posts = query
        .with(Post::terms)
        .order_by(Post::created_at.desc())
        .order_by(Post::id.desc())
        .for_page(page.into(), per_page.into())
        .get()
        .await?;

    let settings = SiteSettings::load().await?;
    let mut items = Vec::with_capacity(posts.len());
    for post in &posts {
        items.push(view(post, &settings, false).await?);
    }
    Ok(json!({
        "items": items,
        "total": total,
        "page": page,
        "per_page": per_page,
        "has_more": u64::from(page) * u64::from(per_page) < total as u64,
    }))
}

/// Get one post or page, including its Markdown `content`, terms, SEO meta and public URL.
/// Look it up by `id`, or by `slug` (with `kind`, default `post`).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPost {
    /// Post or page id.
    id: Option<i64>,
    /// Slug, used when `id` is omitted.
    slug: Option<String>,
    /// Kind to search when looking up by slug. Defaults to `post`.
    kind: Option<PostKind>,
}

pub async fn get_post(_: &User, args: GetPost) -> ToolResult {
    let post = match (args.id, args.slug.as_deref()) {
        (Some(id), _) => find(id).await?,
        (None, Some(slug)) => Post::query()
            .with(Post::terms)
            .filter(Post::kind.eq(args.kind.unwrap_or(PostKind::Post)))
            .filter(Post::slug.eq(slug))
            .first()
            .await?
            .ok_or_else(|| ToolError::new(format!("No {} with slug `{slug}` exists.", kind_name(args.kind))))?,
        (None, None) => return Err(ToolError::new("Pass either `id` or `slug`.")),
    };
    view(&post, &SiteSettings::load().await?, true).await
}

/// SEO and social metadata. In `update_post`, only the fields you pass change; pass an empty
/// string to clear one.
#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Seo {
    /// `<title>` override, ideally 50-60 characters.
    seo_title: Option<String>,
    /// Meta description, ideally 120-160 characters.
    seo_description: Option<String>,
    /// Absolute or site-relative image URL for social cards.
    og_image: Option<String>,
    /// Canonical URL when the content lives elsewhere first.
    canonical_url: Option<String>,
    /// Ask search engines not to index this item.
    noindex: Option<bool>,
    /// Extra theme-specific values (merged into existing ones; null removes a key).
    custom: Option<Map<String, Value>>,
}

impl Seo {
    fn check(&self, check: &mut Check) {
        check
            .max_len("seo.seo_title", self.seo_title.as_deref(), 255)
            .max_len("seo.seo_description", self.seo_description.as_deref(), 500)
            .max_len("seo.og_image", self.og_image.as_deref(), 2048)
            .max_len("seo.canonical_url", self.canonical_url.as_deref(), 2048);
    }

    fn apply(self, meta: &mut PostMeta) {
        let set = |target: &mut Option<String>, value: Option<String>| {
            if let Some(value) = value {
                *target = Some(value).filter(|v| !v.trim().is_empty());
            }
        };
        set(&mut meta.seo_title, self.seo_title);
        set(&mut meta.seo_description, self.seo_description);
        set(&mut meta.og_image, self.og_image);
        set(&mut meta.canonical_url, self.canonical_url);
        if let Some(noindex) = self.noindex {
            meta.noindex = noindex;
        }
        for (key, value) in self.custom.unwrap_or_default() {
            if value.is_null() {
                meta.custom.remove(&key);
            } else {
                meta.custom.insert(key, value);
            }
        }
    }
}

/// Create a post (dated, appears in the blog index and feeds) or a page (timeless, can be
/// nested under a parent page). `content` is Markdown: start with body text or `##` headings,
/// never repeat the title as `#`. Categories and tags are given by name and created if missing.
/// New items are drafts unless `status` is `published`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePost {
    /// Plain-text title, at most 255 characters.
    #[schemars(length(min = 1, max = 255))]
    title: String,
    /// Markdown body.
    #[serde(default)]
    content: String,
    /// Defaults to `post`.
    kind: Option<PostKind>,
    /// URL slug like `my-first-post`. Generated from the title when omitted.
    #[schemars(pattern(SLUG_PATTERN))]
    slug: Option<String>,
    /// One or two sentence summary used in listings and as the default meta description.
    excerpt: Option<String>,
    /// Defaults to `draft`.
    status: Option<PostStatus>,
    /// RFC 3339 publication date, e.g. `2026-12-17T09:00:00Z`. A future date schedules the
    /// item. Defaults to now when publishing.
    published_at: Option<String>,
    /// Category names (posts only), created when missing.
    #[serde(default)]
    categories: Vec<String>,
    /// Tag names (posts only), created when missing.
    #[serde(default)]
    tags: Vec<String>,
    /// Parent page id (pages only).
    parent_id: Option<i64>,
    /// Sort order among sibling pages. Defaults to 0.
    menu_order: Option<i32>,
    /// Theme template name, e.g. `full-width`. Omit for the default template.
    template: Option<String>,
    /// Media id of the featured image (see `list_media` / `upload_media`).
    featured_media_id: Option<i64>,
    seo: Option<Seo>,
}

pub async fn create_post(user: &User, args: CreatePost) -> ToolResult {
    let kind = args.kind.unwrap_or(PostKind::Post);
    let mut check = Check::default();
    check
        .not_blank("title", Some(&args.title))
        .max_len("title", Some(&args.title), 255)
        .slug("slug", args.slug.as_deref())
        .max_len("slug", args.slug.as_deref(), 200)
        .max_len("excerpt", args.excerpt.as_deref(), 1000)
        .max_len("template", args.template.as_deref(), 100);
    if let Some(seo) = &args.seo {
        seo.check(&mut check);
    }
    check.done()?;
    check_relations(kind, None, args.parent_id, args.featured_media_id).await?;
    let published_at = args
        .published_at
        .as_deref()
        .map(|at| parse_timestamp("published_at", at))
        .transpose()?;
    let status = args.status.unwrap_or(PostStatus::Draft);
    let mut meta = PostMeta::default();
    args.seo.unwrap_or_default().apply(&mut meta);

    let mut create = Post::create()
        .user(user)
        .kind(kind)
        .title(args.title.trim())
        .content(args.content)
        .status(status)
        .menu_order(args.menu_order.unwrap_or(0))
        .meta(meta);
    if let Some(slug) = args.slug {
        create = create.slug(slug);
    }
    if let Some(excerpt) = args.excerpt {
        create = create.excerpt(excerpt);
    }
    if let Some(at) = published_at.or_else(|| (status == PostStatus::Published).then(now)) {
        create = create.published_at(at);
    }
    if let Some(parent_id) = args.parent_id {
        create = create.parent_id(parent_id);
    }
    if let Some(template) = args.template {
        create = create.template(template);
    }
    if let Some(media_id) = args.featured_media_id {
        create = create.featured_media_id(media_id);
    }
    let post = create.await?;

    let mut term_ids = resolve_terms(Taxonomy::Category, &args.categories).await?;
    term_ids.extend(resolve_terms(Taxonomy::Tag, &args.tags).await?);
    if !term_ids.is_empty() {
        post.terms().attach(&term_ids).await?;
    }

    let post = find(post.id).await?;
    Entry::new(
        "created",
        Some(ModelRef::of(&post)),
        format!("Created {} \"{}\"", kind_name(Some(kind)), post.title),
    )
    .property("title", post.title.clone())
    .property("status", json!(post.status))
    .log(user)
    .await?;
    view(&post, &SiteSettings::load().await?, true).await
}

/// Change some fields of a post or page; omitted fields keep their values and `null` clears
/// nullable ones. `categories`/`tags`, when given, replace the current set (names, created if
/// missing). Use `publish_post`/`unpublish_post` to change visibility.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdatePost {
    /// Post or page id.
    id: i64,
    #[schemars(length(min = 1, max = 255))]
    title: Option<String>,
    /// New Markdown body (replaces the whole body).
    content: Option<String>,
    /// New URL slug. Changing it breaks existing links.
    #[schemars(pattern(SLUG_PATTERN))]
    slug: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    excerpt: Option<Option<String>>,
    /// RFC 3339 publication date; `null` clears it.
    #[serde(default, deserialize_with = "nullable")]
    published_at: Option<Option<String>>,
    categories: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    #[serde(default, deserialize_with = "nullable")]
    parent_id: Option<Option<i64>>,
    menu_order: Option<i32>,
    #[serde(default, deserialize_with = "nullable")]
    template: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    featured_media_id: Option<Option<i64>>,
    seo: Option<Seo>,
}

pub async fn update_post(user: &User, args: UpdatePost) -> ToolResult {
    let mut check = Check::default();
    check
        .not_blank("title", args.title.as_deref())
        .max_len("title", args.title.as_deref(), 255)
        .slug("slug", args.slug.as_deref())
        .max_len("slug", args.slug.as_deref(), 200)
        .max_len("excerpt", args.excerpt.clone().flatten().as_deref(), 1000)
        .max_len("template", args.template.clone().flatten().as_deref(), 100);
    if let Some(seo) = &args.seo {
        seo.check(&mut check);
    }
    check.done()?;

    let mut post = find(args.id).await?;
    check_relations(
        post.kind,
        Some(post.id),
        args.parent_id.flatten(),
        args.featured_media_id.flatten(),
    )
    .await?;
    let published_at = match args.published_at {
        Some(Some(at)) => Some(Some(parse_timestamp("published_at", &at)?)),
        Some(None) => Some(None),
        None => None,
    };
    let before = view(&post, &SiteSettings::load().await?, true).await?;
    let meta = args.seo.map(|seo| {
        let mut meta = post.meta.clone().unwrap_or_default();
        seo.apply(&mut meta);
        meta
    });

    let mut update = post.update();
    if let Some(title) = args.title {
        update = update.title(title.trim().to_owned());
    }
    if let Some(content) = args.content {
        update = update.content(content);
    }
    if let Some(slug) = args.slug {
        update = update.slug(slug);
    }
    if let Some(excerpt) = args.excerpt {
        update = update.excerpt(excerpt);
    }
    if let Some(at) = published_at {
        update = update.published_at(at);
    }
    if let Some(parent_id) = args.parent_id {
        update = update.parent_id(parent_id);
    }
    if let Some(menu_order) = args.menu_order {
        update = update.menu_order(menu_order);
    }
    if let Some(template) = args.template {
        update = update.template(template);
    }
    if let Some(media_id) = args.featured_media_id {
        update = update.featured_media_id(media_id);
    }
    if let Some(meta) = meta {
        update = update.meta(meta);
    }
    update.await?;

    for (taxonomy, names) in [(Taxonomy::Category, args.categories), (Taxonomy::Tag, args.tags)] {
        if let Some(names) = names {
            replace_terms(&post, taxonomy, &names).await?;
        }
    }

    let post = find(post.id).await?;
    let after = view(&post, &SiteSettings::load().await?, true).await?;
    let changes = diff(&before, &after);
    if changes.is_some() {
        Entry::new(
            "updated",
            Some(ModelRef::of(&post)),
            format!("Updated \"{}\"", post.title),
        )
        .changes(changes)
        .log(user)
        .await?;
    }
    Ok(after)
}

/// A post or page id.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PostId {
    /// Post or page id.
    id: i64,
}

/// Permanently delete a post or page (child pages become top-level). Prefer `unpublish_post`
/// to take something offline reversibly.
pub async fn delete_post(user: &User, PostId { id }: PostId) -> ToolResult {
    let post = find(id).await?;
    let subject = ModelRef::of(&post);
    let title = post.title.clone();
    post.delete().await?;
    Entry::new("deleted", Some(subject), format!("Deleted \"{title}\""))
        .property("title", title)
        .log(user)
        .await?;
    Ok(json!({ "deleted": true, "id": id }))
}

/// Publish a post or page: sets status `published` and `published_at` (now, or the given
/// date; a future date schedules it). Changes go live with the next `build_site`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublishPost {
    /// Post or page id.
    id: i64,
    /// RFC 3339 date; defaults to now.
    published_at: Option<String>,
}

pub async fn publish_post(user: &User, args: PublishPost) -> ToolResult {
    let at = match args.published_at.as_deref() {
        Some(at) => parse_timestamp("published_at", at)?,
        None => now(),
    };
    let mut post = find(args.id).await?;
    update!(post {
        status: PostStatus::Published,
        published_at: at,
    })
    .await?;
    Entry::new(
        "published",
        Some(ModelRef::of(&post)),
        format!("Published \"{}\"", post.title),
    )
    .property("published_at", json!(post.published_at))
    .log(user)
    .await?;
    let mut result = view(&post, &SiteSettings::load().await?, false).await?;
    result["scheduled"] = json!(!post.is_published());
    Ok(result)
}

/// Turn a published post or page back into a draft. It disappears from the site with the
/// next `build_site`.
pub async fn unpublish_post(user: &User, PostId { id }: PostId) -> ToolResult {
    let mut post = find(id).await?;
    update!(post {
        status: PostStatus::Draft
    })
    .await?;
    Entry::new(
        "unpublished",
        Some(ModelRef::of(&post)),
        format!("Unpublished \"{}\"", post.title),
    )
    .log(user)
    .await?;
    view(&post, &SiteSettings::load().await?, false).await
}

/// Render a post or page with the active theme exactly as the static site would, without
/// publishing anything. Returns the full HTML document.
pub async fn preview_post(_: &User, PostId { id }: PostId) -> ToolResult {
    let post = find(id).await?;
    let html = crate::publishing::preview(&post).await?;
    Ok(json!({ "id": post.id, "permalink": crate::publishing::permalink(&post).await?, "html": html }))
}

pub(crate) async fn find(id: i64) -> Result<Post, ToolError> {
    Post::query()
        .with(Post::terms)
        .filter(Post::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| ToolError::not_found("post or page", id))
}

/// The JSON shape tools return for a post, with terms, permalink and absolute URL.
pub(crate) async fn view(post: &Post, settings: &SiteSettings, with_content: bool) -> ToolResult {
    let permalink = crate::publishing::permalink(post).await?;
    let names = |taxonomy| {
        post.terms
            .iter()
            .filter(|term| term.taxonomy == taxonomy)
            .map(|term| json!({ "id": term.id, "name": term.name, "slug": term.slug }))
            .collect::<Vec<_>>()
    };
    let mut view = json!({
        "id": post.id,
        "kind": post.kind,
        "title": post.title,
        "slug": post.slug,
        "status": post.status,
        "published_at": post.published_at,
        "live": post.is_published(),
        "excerpt": post.excerpt,
        "categories": names(Taxonomy::Category),
        "tags": names(Taxonomy::Tag),
        "parent_id": post.parent_id,
        "menu_order": post.menu_order,
        "template": post.template,
        "featured_media_id": post.featured_media_id,
        "seo": post.meta.clone().unwrap_or_default(),
        "author_id": post.user_id,
        "permalink": permalink,
        "url": format!("{}{permalink}", settings.base_url.trim_end_matches('/')),
        "created_at": post.created_at,
        "updated_at": post.updated_at,
    });
    if with_content {
        view["content"] = json!(post.content);
    }
    Ok(view)
}

async fn check_relations(
    kind: PostKind,
    id: Option<i64>,
    parent_id: Option<i64>,
    featured_media_id: Option<i64>,
) -> Result<(), ToolError> {
    if let Some(parent_id) = parent_id {
        if kind != PostKind::Page {
            return Err(ToolError::new("Only pages can have a `parent_id`."));
        }
        if Some(parent_id) == id {
            return Err(ToolError::new("A page cannot be its own parent."));
        }
        let parent = Post::find(parent_id)
            .await?
            .ok_or_else(|| ToolError::not_found("parent page", parent_id))?;
        if parent.kind != PostKind::Page {
            return Err(ToolError::new(format!(
                "`parent_id` {parent_id} is a post, not a page."
            )));
        }
    }
    if let Some(media_id) = featured_media_id
        && crate::media::find(media_id).await?.is_none()
    {
        return Err(ToolError::not_found("media item", media_id));
    }
    Ok(())
}

/// Finds terms by name or slug, creating the missing ones.
pub(crate) async fn resolve_terms(taxonomy: Taxonomy, names: &[String]) -> Result<Vec<i64>, ToolError> {
    let mut ids = Vec::with_capacity(names.len());
    for name in names.iter().map(|name| name.trim()).filter(|name| !name.is_empty()) {
        if name.chars().count() > 255 {
            return Err(ToolError::new(format!(
                "Term name `{name}` is longer than 255 characters."
            )));
        }
        let existing = Term::query()
            .filter(Term::taxonomy.eq(taxonomy))
            .filter(Term::name.eq(name) | Term::slug.eq(name) | Term::slug.eq(slugify(name)))
            .first()
            .await?;
        let term = match existing {
            Some(term) => term,
            None => laravel::model::create!(Term { taxonomy, name }).await?,
        };
        if !ids.contains(&term.id) {
            ids.push(term.id);
        }
    }
    Ok(ids)
}

async fn replace_terms(post: &Post, taxonomy: Taxonomy, names: &[String]) -> Result<(), ToolError> {
    let mut ids: Vec<i64> = post
        .terms
        .iter()
        .filter(|term| term.taxonomy != taxonomy)
        .map(|term| term.id)
        .collect();
    ids.extend(resolve_terms(taxonomy, names).await?);
    post.terms().sync(&ids).await?;
    Ok(())
}

/// Approximates the generated slug so "Rust Lang" finds the existing `rust-lang` term.
fn slugify(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn kind_name(kind: Option<PostKind>) -> &'static str {
    match kind.unwrap_or(PostKind::Post) {
        PostKind::Post => "post",
        PostKind::Page => "page",
    }
}

fn now() -> Timestamp {
    laravel::now().into()
}
