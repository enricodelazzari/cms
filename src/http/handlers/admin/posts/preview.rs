use laravel::view::Html;

use crate::models::Post;
use crate::publishing;

/// Rendered in an iframe by the editor; works for pages too since both live in `posts`.
pub async fn show(post: Post) -> Html {
    match publishing::preview(&post).await {
        Ok(html) => Html::raw(html),
        Err(error) => Html::raw(format!(
            "<!DOCTYPE html><p style=\"font-family:sans-serif;color:#b91c1c\">Preview unavailable: {}</p>",
            escape(&error.to_string())
        )),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
