use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Post, PostKind, SiteSettings};

#[laravel::input]
#[validate(authenticated)]
#[derive(Serialize)]
pub struct SettingsForm {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(max_length(255))]
    pub tagline: Option<String>,
    #[validate(required, url)]
    pub base_url: String,
    #[validate(required, max_length(16))]
    pub language: String,
    #[validate(required, max_length(64))]
    pub theme: String,
    #[validate(required, min_value(1), max_value(100))]
    pub posts_per_page: u32,
    #[validate(exists(Post::id))]
    pub front_page_id: Option<i64>,
    #[validate(required, max_length(255), starts_with("/"))]
    pub post_permalink: String,
}

pub async fn edit() -> laravel::Result<Page> {
    let settings = SiteSettings::load().await?;
    let pages: Vec<_> = Post::query()
        .filter(Post::kind.eq(PostKind::Page))
        .order_by(Post::title.asc())
        .get()
        .await?
        .into_iter()
        .map(|page| serde_json::json!({ "id": page.id, "title": page.title }))
        .collect();

    Ok(inertia::render("Admin/Settings", props! { settings, pages }))
}

pub async fn update(Valid(form): Valid<SettingsForm>) -> laravel::Result<Redirect> {
    if !form.post_permalink.contains("{slug}") {
        invalid!(post_permalink => "The permalink must contain {slug}.");
    }
    let form = SettingsForm {
        tagline: Some(form.tagline.unwrap_or_default()),
        base_url: form.base_url.trim_end_matches('/').to_owned(),
        ..form
    };
    if let serde_json::Value::Object(values) = serde_json::to_value(&form)? {
        for (key, value) in values {
            SiteSettings::put(&key, value).await?;
        }
    }
    inertia::flash("toast", "Settings saved.")?;

    Ok(redirect!(edit))
}
