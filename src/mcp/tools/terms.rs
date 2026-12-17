use laravel::db;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use spatie_activitylog::ModelRef;

use super::{Check, SLUG_PATTERN, ToolError, ToolResult, nullable};
use crate::mcp::audit::{Entry, diff};
use crate::models::{Taxonomy, Term, User};

/// List categories and/or tags with how many posts use each.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTerms {
    /// Only this taxonomy; omit for both.
    taxonomy: Option<Taxonomy>,
    /// Text to look for in the name.
    search: Option<String>,
}

#[derive(db::FromRow)]
struct Usage {
    term_id: i64,
    posts: i64,
}

pub async fn list_terms(_: &User, args: ListTerms) -> ToolResult {
    let mut query = Term::query();
    if let Some(taxonomy) = args.taxonomy {
        query = query.filter(Term::taxonomy.eq(taxonomy));
    }
    if let Some(search) = args.search.as_deref() {
        query = query.filter(Term::name.contains(search));
    }
    let terms = query.order_by(Term::taxonomy).order_by(Term::name).get().await?;

    let usage: Vec<Usage> = db::table("post_term")
        .select((db::col("term_id"), db::col("*").count().alias("posts")))
        .group_by([db::col("term_id")])
        .get()
        .await?;
    let count = |id| usage.iter().find(|u| u.term_id == id).map_or(0, |u| u.posts);

    let items: Vec<_> = terms.iter().map(|term| view(term, count(term.id))).collect();
    Ok(json!({ "items": items }))
}

/// Create a category (hierarchical, a post's main section) or tag (free-form keyword).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTerm {
    taxonomy: Taxonomy,
    #[schemars(length(min = 1, max = 255))]
    name: String,
    /// URL slug; generated from the name when omitted.
    #[schemars(pattern(SLUG_PATTERN))]
    slug: Option<String>,
    /// Shown on the term's archive page.
    description: Option<String>,
    /// Parent category id (categories only).
    parent_id: Option<i64>,
}

pub async fn create_term(user: &User, args: CreateTerm) -> ToolResult {
    Check::default()
        .not_blank("name", Some(&args.name))
        .max_len("name", Some(&args.name), 255)
        .slug("slug", args.slug.as_deref())
        .max_len("description", args.description.as_deref(), 2000)
        .done()?;
    check_parent(args.taxonomy, None, args.parent_id).await?;
    let duplicate = Term::query()
        .filter(Term::taxonomy.eq(args.taxonomy))
        .filter(Term::name.eq(args.name.trim()))
        .first()
        .await?;
    if let Some(term) = duplicate {
        let what = match args.taxonomy {
            Taxonomy::Category => "category",
            Taxonomy::Tag => "tag",
        };
        return Err(ToolError::new(format!(
            "A {what} named `{}` already exists (id {}); use update_term to change it.",
            term.name, term.id
        )));
    }

    let mut create = Term::create().taxonomy(args.taxonomy).name(args.name.trim());
    if let Some(slug) = args.slug {
        create = create.slug(slug);
    }
    if let Some(description) = args.description {
        create = create.description(description);
    }
    if let Some(parent_id) = args.parent_id {
        create = create.parent_id(parent_id);
    }
    let term = create.await?;
    Entry::new(
        "created",
        Some(ModelRef::of(&term)),
        format!("Created term \"{}\"", term.name),
    )
    .log(user)
    .await?;
    Ok(view(&term, 0))
}

/// Rename a category or tag or change its slug, description or parent. Omitted fields are
/// kept; `null` clears nullable ones.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateTerm {
    /// Term id.
    id: i64,
    #[schemars(length(min = 1, max = 255))]
    name: Option<String>,
    #[schemars(pattern(SLUG_PATTERN))]
    slug: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    description: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    parent_id: Option<Option<i64>>,
}

pub async fn update_term(user: &User, args: UpdateTerm) -> ToolResult {
    Check::default()
        .not_blank("name", args.name.as_deref())
        .max_len("name", args.name.as_deref(), 255)
        .slug("slug", args.slug.as_deref())
        .max_len("description", args.description.clone().flatten().as_deref(), 2000)
        .done()?;
    let mut term = Term::find(args.id)
        .await?
        .ok_or_else(|| ToolError::not_found("term", args.id))?;
    check_parent(term.taxonomy, Some(term.id), args.parent_id.flatten()).await?;
    let before = term.clone();

    let mut update = term.update();
    if let Some(name) = args.name {
        update = update.name(name.trim().to_owned());
    }
    if let Some(slug) = args.slug {
        update = update.slug(slug);
    }
    if let Some(description) = args.description {
        update = update.description(description);
    }
    if let Some(parent_id) = args.parent_id {
        update = update.parent_id(parent_id);
    }
    update.await?;

    if let Some(changes) = diff(&before, &term) {
        Entry::new(
            "updated",
            Some(ModelRef::of(&term)),
            format!("Updated term \"{}\"", term.name),
        )
        .changes(Some(changes))
        .log(user)
        .await?;
    }
    Ok(view(&term, 0))
}

/// A term id.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TermId {
    /// Term id.
    id: i64,
}

/// Delete a category or tag. Posts keep existing but lose the term; child categories become
/// top-level.
pub async fn delete_term(user: &User, TermId { id }: TermId) -> ToolResult {
    let term = Term::find(id).await?.ok_or_else(|| ToolError::not_found("term", id))?;
    let subject = ModelRef::of(&term);
    let name = term.name.clone();
    term.delete().await?;
    Entry::new("deleted", Some(subject), format!("Deleted term \"{name}\""))
        .property("name", name)
        .log(user)
        .await?;
    Ok(json!({ "deleted": true, "id": id }))
}

async fn check_parent(taxonomy: Taxonomy, id: Option<i64>, parent_id: Option<i64>) -> Result<(), ToolError> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };
    if taxonomy != Taxonomy::Category {
        return Err(ToolError::new("Only categories can have a `parent_id`."));
    }
    if Some(parent_id) == id {
        return Err(ToolError::new("A category cannot be its own parent."));
    }
    match Term::find(parent_id).await? {
        Some(parent) if parent.taxonomy == Taxonomy::Category => Ok(()),
        _ => Err(ToolError::not_found("category", parent_id)),
    }
}

fn view(term: &Term, posts: i64) -> serde_json::Value {
    json!({
        "id": term.id,
        "taxonomy": term.taxonomy,
        "name": term.name,
        "slug": term.slug,
        "description": term.description,
        "parent_id": term.parent_id,
        "posts": posts,
    })
}
