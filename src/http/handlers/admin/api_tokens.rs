use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{ApiToken, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(255))]
    pub name: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .order_by(ApiToken::id.desc())
        .get()
        .await?;
    let mcp_url = format!("{}/mcp", laravel::config().app.url.trim_end_matches('/'));

    Ok(inertia::render("Admin/ApiTokens/Index", props! { tokens, mcp_url }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewToken>,
) -> laravel::Result<Redirect> {
    let (token, plain) = ApiToken::issue(&user, &form.name).await?;
    inertia::flash("token", json!({ "name": token.name, "plain": plain }))?;

    Ok(redirect!(index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, token: ApiToken) -> laravel::Result<Redirect> {
    (token.user_id == user.id).then_some(()).or_abort(404)?;
    token.delete().await?;
    inertia::flash("toast", "Token revoked.")?;

    Ok(redirect!(index))
}
