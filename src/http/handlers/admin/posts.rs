use laravel::inertia::{self, Page};
use laravel::prelude::*;

use super::content::{self, ContentFilters, ContentForm};
use crate::models::{Post, PostKind, User};

pub mod preview;

pub async fn index(Query(filters): Query<ContentFilters>) -> laravel::Result<Page> {
    content::index(PostKind::Post, filters).await
}

pub async fn create() -> laravel::Result<Page> {
    content::form(PostKind::Post, None).await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ContentForm>,
) -> laravel::Result<Redirect> {
    let post = content::save(PostKind::Post, &user, None, form).await?;
    inertia::flash("toast", "Post created.")?;

    Ok(redirect!(edit, &post))
}

pub async fn edit(post: Post) -> laravel::Result<Page> {
    content::form(PostKind::Post, Some(ensure_post(post)?)).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    post: Post,
    Valid(form): Valid<ContentForm>,
) -> laravel::Result<Redirect> {
    let post = content::save(PostKind::Post, &user, Some(ensure_post(post)?), form).await?;
    inertia::flash("toast", "Post saved.")?;

    Ok(redirect!(edit, &post))
}

pub async fn destroy(post: Post) -> laravel::Result<Redirect> {
    content::destroy(ensure_post(post)?).await?;
    inertia::flash("toast", "Post deleted.")?;

    Ok(redirect!(index))
}

fn ensure_post(post: Post) -> laravel::Result<Post> {
    (post.kind == PostKind::Post).then_some(post).or_abort(404)
}
