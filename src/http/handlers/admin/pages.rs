use laravel::inertia::{self, Page};
use laravel::prelude::*;

use super::content::{self, ContentFilters, ContentForm};
use crate::models::{Post, PostKind, User};

pub async fn index(Query(filters): Query<ContentFilters>) -> laravel::Result<Page> {
    content::index(PostKind::Page, filters).await
}

pub async fn create() -> laravel::Result<Page> {
    content::form(PostKind::Page, None).await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ContentForm>,
) -> laravel::Result<Redirect> {
    let page = content::save(PostKind::Page, &user, None, form).await?;
    inertia::flash("toast", "Page created.")?;

    Ok(redirect!(edit, page.id))
}

pub async fn edit(Params(id): Params<i64>) -> laravel::Result<Page> {
    content::form(PostKind::Page, Some(find_page(id).await?)).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<ContentForm>,
) -> laravel::Result<Redirect> {
    let page = content::save(PostKind::Page, &user, Some(find_page(id).await?), form).await?;
    inertia::flash("toast", "Page saved.")?;

    Ok(redirect!(edit, page.id))
}

pub async fn destroy(Params(id): Params<i64>) -> laravel::Result<Redirect> {
    content::destroy(find_page(id).await?).await?;
    inertia::flash("toast", "Page deleted.")?;

    Ok(redirect!(index))
}

/// Pages share the `posts` table, so `{page}` can't use model binding.
async fn find_page(id: i64) -> laravel::Result<Post> {
    Post::query()
        .filter(Post::id.eq(id) & Post::kind.eq(PostKind::Page))
        .first()
        .await?
        .or_abort(404)
}
