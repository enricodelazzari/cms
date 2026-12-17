use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::media;

const PER_PAGE: u32 = 48;

#[laravel::query]
pub struct MediaFilters {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UploadMedia {
    #[validate(required, max_kilobytes(16384))]
    pub file: UploadedFile,
    #[validate(max_length(255))]
    pub alt: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditMedia {
    #[validate(max_length(255))]
    pub alt: Option<String>,
}

pub async fn index(Query(filters): Query<MediaFilters>) -> Page {
    let (items, error) = match media::list(filters.page, PER_PAGE).await {
        Ok(items) => (items, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let has_more = items.len() == PER_PAGE as usize;

    inertia::render(
        "Admin/Media/Index",
        props! { items, error, page => filters.page, has_more },
    )
}

pub async fn store(Valid(form): Valid<UploadMedia>) -> laravel::Result<Redirect> {
    let name = form.file.client_name().to_owned();
    let bytes = form.file.bytes().await?.to_vec();
    match media::store(bytes, &name, form.alt).await {
        Ok(item) => inertia::flash("toast", format!("Uploaded {}.", item.file_name))?,
        Err(error) => invalid!(file => format!("Upload failed: {error}")),
    }

    Ok(redirect!(index))
}

pub async fn update(Params(id): Params<i64>, Valid(form): Valid<EditMedia>) -> laravel::Result<Redirect> {
    match media::update_alt(id, form.alt).await {
        Ok(Some(_)) => inertia::flash("toast", "Alt text saved.")?,
        Ok(None) => return Err(laravel::abort(404)),
        Err(error) => invalid!(alt => format!("Could not save: {error}")),
    }

    Ok(Redirect::back())
}

pub async fn destroy(Params(id): Params<i64>) -> laravel::Result<Redirect> {
    match media::delete(id).await {
        Ok(true) => inertia::flash("toast", "Media deleted.")?,
        Ok(false) => inertia::flash("error", "That file no longer exists.")?,
        Err(error) => inertia::flash("error", format!("Could not delete: {error}"))?,
    }

    Ok(redirect!(index))
}
