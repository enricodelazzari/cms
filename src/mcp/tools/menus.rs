use laravel::db::Json;
use laravel::model::{create, update};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use spatie_activitylog::ModelRef;

use super::{Check, SLUG_PATTERN, ToolError, ToolResult};
use crate::mcp::audit::{Entry, diff};
use crate::models::{Menu, MenuItem, Post, User};

/// List every navigation menu with its theme location and nested items.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMenus {}

pub async fn list_menus(_: &User, _: ListMenus) -> ToolResult {
    let menus = Menu::query().order_by(Menu::location).get().await?;
    Ok(json!({ "items": menus }))
}

/// One menu entry: link either to a `url` or to a post/page by `post_id` (its permalink is
/// filled in for you).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MenuItemInput {
    #[schemars(length(min = 1, max = 255))]
    label: String,
    /// Site-relative (`/about/`) or absolute URL.
    url: Option<String>,
    /// Link to this post or page instead of a URL.
    post_id: Option<i64>,
    /// Sub-items (at most 3 levels in total).
    #[serde(default)]
    children: Vec<MenuItemInput>,
}

/// Create or replace the menu at a theme location (e.g. `primary`, `footer`). The given items
/// replace all existing ones.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMenu {
    /// Theme location, e.g. `primary` or `footer`.
    #[schemars(pattern(SLUG_PATTERN))]
    location: String,
    /// Human name; defaults to the capitalised location.
    name: Option<String>,
    items: Vec<MenuItemInput>,
}

pub async fn set_menu(user: &User, args: SetMenu) -> ToolResult {
    Check::default()
        .slug("location", Some(&args.location))
        .max_len("location", Some(&args.location), 100)
        .not_blank("name", args.name.as_deref())
        .max_len("name", args.name.as_deref(), 255)
        .done()?;
    let items = Box::pin(resolve(args.items, 1)).await?;
    let name = args.name.unwrap_or_else(|| capitalise(&args.location));

    let existing = Menu::query().filter(Menu::location.eq(&args.location)).first().await?;
    let menu = match existing {
        Some(mut menu) => {
            let before = menu.clone();
            update!(menu {
                name,
                items: Json(items),
            })
            .await?;
            let changes = diff(&before, &menu);
            if changes.is_some() {
                Entry::new(
                    "updated",
                    Some(ModelRef::of(&menu)),
                    format!("Updated menu \"{}\"", menu.location),
                )
                .changes(changes)
                .log(user)
                .await?;
            }
            menu
        }
        None => {
            let menu = create!(Menu {
                location: args.location,
                name,
                items: Json(items),
            })
            .await?;
            Entry::new(
                "created",
                Some(ModelRef::of(&menu)),
                format!("Created menu \"{}\"", menu.location),
            )
            .log(user)
            .await?;
            menu
        }
    };
    Ok(json!(menu))
}

async fn resolve(inputs: Vec<MenuItemInput>, depth: usize) -> Result<Vec<MenuItem>, ToolError> {
    if depth > 3 && !inputs.is_empty() {
        return Err(ToolError::new("Menus may be nested at most 3 levels deep."));
    }
    let mut items = Vec::with_capacity(inputs.len());
    for input in inputs {
        let label = input.label.trim().to_owned();
        Check::default()
            .not_blank("items.label", Some(&label))
            .max_len("items.label", Some(&label), 255)
            .done()?;
        let url = match (input.url, input.post_id) {
            (Some(url), None) if !url.trim().is_empty() => url.trim().to_owned(),
            (None, Some(post_id)) => {
                let post = Post::find(post_id)
                    .await?
                    .ok_or_else(|| ToolError::not_found("post or page", post_id))?;
                crate::publishing::permalink(&post).await?
            }
            _ => {
                return Err(ToolError::new(format!(
                    "Menu item `{label}` needs exactly one of `url` or `post_id`."
                )));
            }
        };
        let children = Box::pin(resolve(input.children, depth + 1)).await?;
        items.push(MenuItem { label, url, children });
    }
    Ok(items)
}

fn capitalise(location: &str) -> String {
    let mut chars = location.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect::<String>().replace('-', " "))
        .unwrap_or_default()
}
