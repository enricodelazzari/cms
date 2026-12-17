use laravel::db;
use laravel::model::{BelongsTo, BelongsToMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use spatie_sluggable::{SlugOptions, slug_hooks};

use crate::models::{Term, User};

/// WordPress-style content kind: posts are dated and syndicated, pages are hierarchical and timeless.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostKind {
    Post,
    Page,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostStatus {
    Draft,
    Published,
}

/// SEO and theme metadata that doesn't deserve its own column.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
pub struct PostMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seo_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seo_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_url: Option<String>,
    #[serde(default)]
    pub noindex: bool,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub custom: serde_json::Map<String, serde_json::Value>,
}

/// Content is Markdown; the static generator renders it to HTML.
#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub user_id: Option<i64>,
    #[default]
    pub kind: PostKind,
    pub title: String,
    pub slug: Option<String>,
    pub excerpt: Option<String>,
    pub content: String,
    #[default]
    pub status: PostStatus,
    pub published_at: Option<Timestamp>,
    pub parent_id: Option<i64>,
    #[default]
    pub menu_order: i32,
    pub template: Option<String>,
    pub featured_media_id: Option<i64>,
    pub meta: Option<PostMeta>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to_many]
    pub terms: BelongsToMany<Term>,
}

impl Post {
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::title)
            .prevent_overwrite()
            .extra_scope(|query, context| {
                query.filter(Post::kind.eq(context.get(Post::kind).copied().unwrap_or(PostKind::Post)))
            })
    }

    pub fn is_published(&self) -> bool {
        self.status == PostStatus::Published && self.published_at.is_some_and(|at| at <= laravel::now().into())
    }
}

slug_hooks!(Post, Post::slug_options());
