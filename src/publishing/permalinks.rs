use std::collections::HashMap;

use laravel::time::Timestamp;

use crate::models::{Post, PostKind, SiteSettings, Taxonomy, Term};

/// Resolves site-relative URL paths ("/2026/12/hello/") for every kind of content.
pub struct Permalinks<'a> {
    pub settings: &'a SiteSettings,
    /// Every page by id, published or not, so hierarchical paths survive a draft parent.
    pub pages: &'a HashMap<i64, Post>,
}

impl Permalinks<'_> {
    pub fn post(&self, post: &Post) -> String {
        match post.kind {
            PostKind::Post => post_path(&self.settings.post_permalink, post),
            PostKind::Page if self.settings.front_page_id == Some(post.id) => "/".into(),
            PostKind::Page => self.page(post),
        }
    }

    fn page(&self, page: &Post) -> String {
        let mut segments = vec![slug(page)];
        let mut parent_id = page.parent_id;
        while let Some(parent) = parent_id.and_then(|id| self.pages.get(&id)) {
            if segments.len() > 16 || parent.id == page.id {
                break;
            }
            segments.push(slug(parent));
            parent_id = parent.parent_id;
        }
        segments.reverse();
        format!("/{}/", segments.join("/"))
    }
}

pub fn term(term: &Term) -> String {
    let base = match term.taxonomy {
        Taxonomy::Category => "category",
        Taxonomy::Tag => "tag",
    };
    format!("/{base}/{}/", term.slug.as_deref().unwrap_or_default())
}

/// The path of page `number` of a paginated listing rooted at `base` ("/" or "/tag/rust/").
pub fn paged(base: &str, number: usize) -> String {
    match number {
        0 | 1 => base.to_owned(),
        n => format!("{base}page/{n}/"),
    }
}

/// The file a URL path is written to: directories get an `index.html`.
pub fn file_for(path: &str) -> String {
    let path = path.trim_start_matches('/');
    if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else if path.rsplit('/').next().is_some_and(|name| name.contains('.')) {
        path.to_owned()
    } else {
        format!("{path}/index.html")
    }
}

/// Applies a `{year}/{month}/{day}/{slug}/{id}` pattern; unpublished posts use their creation date.
pub fn post_path(pattern: &str, post: &Post) -> String {
    let date = date_of(post);
    let path = pattern
        .replace("{year}", &date.strftime("%Y").to_string())
        .replace("{month}", &date.strftime("%m").to_string())
        .replace("{day}", &date.strftime("%d").to_string())
        .replace("{id}", &post.id.to_string())
        .replace("{slug}", &slug(post));
    let path = format!("/{}", path.trim_start_matches('/'));
    path.replace("//", "/")
}

pub fn date_of(post: &Post) -> Timestamp {
    post.published_at.unwrap_or(post.created_at)
}

fn slug(post: &Post) -> String {
    post.slug.clone().unwrap_or_else(|| post.id.to_string())
}
