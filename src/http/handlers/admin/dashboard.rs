use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::{Build, Post, PostKind, PostStatus};

#[laravel::auth::page(home)]
pub async fn show() -> laravel::Result<Page> {
    let mut counts = serde_json::Map::new();
    for (key, kind) in [("posts", PostKind::Post), ("pages", PostKind::Page)] {
        let published = count(kind, PostStatus::Published).await?;
        let draft = count(kind, PostStatus::Draft).await?;
        counts.insert(key.into(), json!({ "published": published, "draft": draft }));
    }

    let recent = Post::query()
        .filter(Post::kind.eq(PostKind::Post))
        .order_by(Post::updated_at.desc())
        .limit(5)
        .get()
        .await?;
    let last_build = Build::query().order_by(Build::id.desc()).first().await?;

    Ok(inertia::render(
        "Admin/Dashboard",
        props! { counts, recent => super::content::summaries(recent), last_build },
    ))
}

async fn count(kind: PostKind, status: PostStatus) -> laravel::Result<u64> {
    Post::query()
        .filter(Post::kind.eq(kind) & Post::status.eq(status))
        .count()
        .await
}
