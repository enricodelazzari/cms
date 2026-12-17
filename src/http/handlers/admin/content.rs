//! Shared logic for the posts and pages resources, which differ only by `PostKind`.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Post, PostKind, PostMeta, PostStatus, Taxonomy, Term, User};
use crate::publishing;

#[laravel::query]
#[derive(Serialize)]
pub struct ContentFilters {
    pub status: Option<PostStatus>,
    #[default]
    #[validate(max_length(100))]
    pub search: String,
}

#[derive(Serialize)]
pub struct PostSummary {
    id: i64,
    title: String,
    slug: Option<String>,
    status: PostStatus,
    published_at: Option<Timestamp>,
    updated_at: Timestamp,
}

impl From<Post> for PostSummary {
    fn from(post: Post) -> Self {
        Self {
            id: post.id,
            title: post.title,
            slug: post.slug,
            status: post.status,
            published_at: post.published_at,
            updated_at: post.updated_at,
        }
    }
}

pub fn summaries(posts: Vec<Post>) -> Vec<PostSummary> {
    posts.into_iter().map(PostSummary::from).collect()
}

#[laravel::input]
#[validate(authenticated)]
pub struct ContentForm {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(max_length(255))]
    pub slug: Option<String>,
    #[validate(max_length(1000))]
    pub excerpt: Option<String>,
    pub content: Option<String>,
    pub status: PostStatus,
    pub published_at: Option<Timestamp>,
    #[validate(exists(Post::id))]
    pub parent_id: Option<i64>,
    #[serde(default)]
    pub menu_order: i32,
    #[validate(max_length(100))]
    pub template: Option<String>,
    #[validate(min_value(1))]
    pub featured_media_id: Option<i64>,
    #[serde(default)]
    pub term_ids: Vec<i64>,
    #[serde(default)]
    #[validate(each(max_length(100)))]
    pub new_tags: Vec<Option<String>>,
    pub meta: Option<MetaForm>,
}

#[laravel::input]
pub struct MetaForm {
    #[validate(max_length(255))]
    pub seo_title: Option<String>,
    #[validate(max_length(500))]
    pub seo_description: Option<String>,
    #[validate(max_length(2048))]
    pub og_image: Option<String>,
    #[validate(url)]
    pub canonical_url: Option<String>,
    #[serde(default)]
    pub noindex: bool,
}

pub async fn index(kind: PostKind, filters: ContentFilters) -> laravel::Result<Page> {
    let search = filters.search.trim().to_owned();
    let posts: Paginator<PostSummary> = Post::query()
        .filter(Post::kind.eq(kind))
        .when_some(filters.status, |query, status| query.filter(Post::status.eq(status)))
        .when(!search.is_empty(), |query| {
            query.filter(Post::title.contains(&search) | Post::content.contains(&search))
        })
        .order_by(Post::updated_at.desc())
        .order_by(Post::id.desc())
        .paginate(20)
        .await?
        .map(PostSummary::from);

    Ok(inertia::render("Admin/Content/Index", props! { kind, posts, filters }))
}

pub async fn form(kind: PostKind, post: Option<Post>) -> laravel::Result<Page> {
    let terms = Term::query().order_by(Term::name.asc()).get().await?;
    let parents: Vec<PostSummary> = match kind {
        PostKind::Page => summaries(
            Post::query()
                .filter(Post::kind.eq(PostKind::Page))
                .when_some(post.as_ref().map(|post| post.id), |query, id| {
                    query.filter(Post::id.ne(id))
                })
                .order_by(Post::title.asc())
                .get()
                .await?,
        ),
        PostKind::Post => Vec::new(),
    };
    let (term_ids, permalink) = match &post {
        Some(post) => {
            let ids: Vec<i64> = post.terms().get().await?.into_iter().map(|term| term.id).collect();
            (ids, Some(publishing::permalink(post).await?))
        }
        None => (Vec::new(), None),
    };

    Ok(inertia::render(
        "Admin/Content/Edit",
        props! { kind, post, term_ids, permalink, terms, parents },
    ))
}

/// Creates or updates a post of `kind` from the form and syncs its terms.
pub async fn save(kind: PostKind, user: &User, existing: Option<Post>, form: ContentForm) -> laravel::Result<Post> {
    let published_at = match (form.status, form.published_at) {
        (PostStatus::Published, None) => Some(laravel::now().into()),
        (_, at) => at,
    };
    let custom = existing
        .as_ref()
        .and_then(|post| post.meta.as_ref())
        .map(|meta| meta.custom.clone())
        .unwrap_or_default();
    let meta = form.meta.map(|meta| PostMeta {
        seo_title: meta.seo_title,
        seo_description: meta.seo_description,
        og_image: meta.og_image,
        canonical_url: meta.canonical_url,
        noindex: meta.noindex,
        custom,
    });
    let content = form.content.unwrap_or_default();

    let post = match existing {
        Some(mut post) => {
            update!(post {
                title: &form.title,
                excerpt: form.excerpt,
                content,
                status: form.status,
                published_at,
                parent_id: form.parent_id,
                menu_order: form.menu_order,
                template: form.template,
                featured_media_id: form.featured_media_id,
                meta,
            })
            .await?;
            if let Some(slug) = form.slug.filter(|slug| post.slug.as_deref() != Some(slug.as_str())) {
                update!(post { slug }).await?;
            }
            post
        }
        None => {
            create!(Post {
                user: user,
                kind,
                title: &form.title,
                slug: form.slug,
                excerpt: form.excerpt,
                content,
                status: form.status,
                published_at,
                parent_id: form.parent_id,
                menu_order: form.menu_order,
                template: form.template,
                featured_media_id: form.featured_media_id,
                meta,
            })
            .await?
        }
    };

    let mut term_ids: Vec<i64> = Term::query()
        .filter(Term::id.is_in(form.term_ids))
        .get()
        .await?
        .into_iter()
        .map(|term| term.id)
        .collect();
    for name in form
        .new_tags
        .iter()
        .flatten()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
    {
        term_ids.push(find_or_create_tag(name).await?.id);
    }
    post.terms().sync(&term_ids).await?;

    Ok(post)
}

pub async fn destroy(post: Post) -> laravel::Result<()> {
    post.terms().sync(&Vec::<i64>::new()).await?;
    post.delete().await?;
    Ok(())
}

async fn find_or_create_tag(name: &str) -> laravel::Result<Term> {
    let existing = Term::query()
        .filter(Term::taxonomy.eq(Taxonomy::Tag) & Term::name.eq(name))
        .first()
        .await?;
    match existing {
        Some(term) => Ok(term),
        None => {
            create!(Term {
                taxonomy: Taxonomy::Tag,
                name
            })
            .await
        }
    }
}
