use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Taxonomy, Term};

#[laravel::input]
#[validate(authenticated)]
pub struct TermForm {
    pub taxonomy: Taxonomy,
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(255))]
    pub slug: Option<String>,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(exists(Term::id))]
    pub parent_id: Option<i64>,
}

pub async fn index() -> laravel::Result<Page> {
    let terms = Term::query()
        .order_by(Term::taxonomy.asc())
        .order_by(Term::name.asc())
        .get()
        .await?;

    Ok(inertia::render("Admin/Terms/Index", props! { terms }))
}

pub async fn store(Valid(form): Valid<TermForm>) -> laravel::Result<Redirect> {
    create!(Term {
        taxonomy: form.taxonomy,
        name: &form.name,
        slug: form.slug,
        description: form.description,
        parent_id: form.parent_id,
    })
    .await?;
    inertia::flash("toast", format!("Created \u{201c}{}\u{201d}.", form.name))?;

    Ok(redirect!(index))
}

pub async fn edit(term: Term) -> laravel::Result<Page> {
    let parents = Term::query()
        .filter(Term::taxonomy.eq(term.taxonomy) & Term::id.ne(term.id))
        .order_by(Term::name.asc())
        .get()
        .await?;

    Ok(inertia::render("Admin/Terms/Edit", props! { term, parents }))
}

pub async fn update(mut term: Term, Valid(form): Valid<TermForm>) -> laravel::Result<Redirect> {
    update!(term {
        taxonomy: form.taxonomy,
        name: &form.name,
        description: form.description,
        parent_id: form.parent_id.filter(|id| *id != term.id),
    })
    .await?;
    if let Some(slug) = form.slug {
        update!(term { slug }).await?;
    }
    inertia::flash("toast", "Term saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(term: Term) -> laravel::Result<Redirect> {
    term.delete().await?;
    inertia::flash("toast", "Term deleted.")?;

    Ok(redirect!(index))
}
