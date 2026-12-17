use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use spatie_sluggable::{SlugOptions, slug_hooks};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Taxonomy {
    Category,
    Tag,
}

#[model(hooks)]
pub struct Term {
    pub id: i64,
    pub taxonomy: Taxonomy,
    pub name: String,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub parent_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Term {
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create(Self::slug)
            .generate_slugs_from(Self::name)
            .prevent_overwrite()
            .extra_scope(|query, context| {
                query.filter(Term::taxonomy.eq(context.get(Term::taxonomy).copied().unwrap_or(Taxonomy::Tag)))
            })
    }
}

slug_hooks!(Term, Term::slug_options());
