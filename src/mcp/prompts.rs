//! Reusable prompts Claude clients surface as slash commands.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::mcp::protocol::RpcError;
use crate::mcp::{resources, tools};

pub fn list() -> Value {
    json!({
        "prompts": [
            {
                "name": "write_blog_post",
                "title": "Write a blog post",
                "description": "Research the site, then draft an SEO-ready blog post as a draft.",
                "arguments": [
                    { "name": "topic", "description": "What the post is about", "required": true },
                    { "name": "tone", "description": "e.g. friendly, expert, playful (default: matches the site)", "required": false },
                    { "name": "length", "description": "short (~400 words), medium (~900) or long (~1800)", "required": false },
                ],
            },
            {
                "name": "plan_site",
                "title": "Plan a new site",
                "description": "Set up settings, the core pages and the primary menu for a new site.",
                "arguments": [
                    { "name": "description", "description": "What the site or business is about and who it is for", "required": true },
                    { "name": "pages", "description": "Pages you want, comma-separated (optional)", "required": false },
                ],
            },
            {
                "name": "seo_review",
                "title": "SEO review of a post",
                "description": "Review a post or page for SEO and readability and propose concrete fixes.",
                "arguments": [
                    { "name": "post_id", "description": "Id of the post or page to review", "required": true },
                ],
            },
        ]
    })
}

pub async fn get(params: Option<Value>) -> Result<Value, RpcError> {
    #[derive(Deserialize)]
    struct Params {
        name: String,
        #[serde(default)]
        arguments: Map<String, Value>,
    }
    let Params { name, arguments } = serde_json::from_value(params.unwrap_or_default())
        .map_err(|error| RpcError::invalid_params(format!("Invalid prompts/get params: {error}")))?;
    let arg = |key: &str| {
        arguments
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    let required =
        |key: &str| arg(key).ok_or_else(|| RpcError::invalid_params(format!("Missing required argument: {key}")));

    let (description, text) = match name.as_str() {
        "write_blog_post" => {
            let topic = required("topic")?;
            let tone = arg("tone").unwrap_or("consistent with the site's existing posts");
            let length = match arg("length").unwrap_or("medium") {
                "short" => "about 400 words",
                "long" => "about 1800 words",
                "medium" => "about 900 words",
                other => other,
            };
            (
                format!("Write a blog post about {topic}"),
                format!(
                    "Write a blog post for this site about: {topic}\n\n\
                     Tone: {tone}. Length: {length}.\n\n\
                     1. Call `get_site_info` and read its guide; call `list_posts` (kind `post`) and `list_terms` \
                     to match the site's voice, avoid duplicates and reuse existing categories.\n\
                     2. Write the body in Markdown with `##` sections (no `#` title), a strong opening and a clear conclusion. \
                     Link to related existing posts by their permalink where useful.\n\
                     3. Call `create_post` as a draft with a 1-2 sentence `excerpt`, one category, 3-6 tags, and \
                     `seo.seo_title` (~55 chars) and `seo.seo_description` (~150 chars).\n\
                     4. Call `preview_post` to check it renders, then summarise the draft and ask me before publishing."
                ),
            )
        }
        "plan_site" => {
            let description = required("description")?;
            let pages = arg("pages").map_or_else(
                || {
                    "Choose the pages such a site needs (typically Home, About, Services or Products, Contact)."
                        .to_owned()
                },
                |pages| format!("Create these pages: {pages}."),
            );
            (
                "Plan and set up a new site".to_owned(),
                format!(
                    "Set up this site: {description}\n\n\
                     1. Call `get_site_info` and read its guide.\n\
                     2. Propose a title, tagline and language, then apply them with `update_settings`.\n\
                     3. {pages} Write real, specific copy in Markdown for each with `create_post` (kind `page`), \
                     including `excerpt` and SEO fields; nest pages with `parent_id` where it helps.\n\
                     4. If there is a Home page, set it as `front_page_id`.\n\
                     5. Create the `primary` menu with `set_menu`, linking pages by `post_id`, and a short `footer` menu.\n\
                     6. Create 2-4 blog categories with `create_term` that fit the site.\n\
                     7. Summarise the plan and what you created; ask me before publishing and building."
                ),
            )
        }
        "seo_review" => {
            let id: i64 = required("post_id")?
                .parse()
                .map_err(|_| RpcError::invalid_params("post_id must be a number"))?;
            let post = tools::posts::find(id)
                .await
                .map_err(|tools::ToolError(message)| RpcError::invalid_params(message))?;
            let document = resources::markdown(&post)
                .await
                .map_err(|tools::ToolError(message)| RpcError::invalid_params(message))?;
            (
                format!("SEO review of \"{}\"", post.title),
                format!(
                    "Review this {kind} (id {id}) for SEO and readability:\n\n{document}\n\
                     Check: the search intent and main keyword, the title and `seo_title` (50-60 chars), \
                     `seo_description` (120-160 chars), the excerpt, the slug, heading structure (`##`/`###`, no `#`), \
                     internal links to other content, image alt text, and readability.\n\
                     List the concrete changes, then offer to apply them with `update_post`.",
                    kind = json!(post.kind).as_str().unwrap_or("post"),
                ),
            )
        }
        _ => return Err(RpcError::invalid_params(format!("Unknown prompt: {name}"))),
    };

    Ok(json!({
        "description": description,
        "messages": [{ "role": "user", "content": { "type": "text", "text": text } }],
    }))
}
