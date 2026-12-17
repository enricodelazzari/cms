//! The tools Claude calls. Each tool is an async fn taking the token's user and a typed argument
//! struct whose doc comment becomes the tool description and whose schemars schema becomes
//! `inputSchema`.

mod builds;
mod media;
mod menus;
pub(crate) mod posts;
mod site;
mod terms;

use schemars::{JsonSchema, SchemaGenerator, json_schema};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};

use crate::mcp::protocol::RpcError;
use crate::models::{BuildStatus, PostKind, PostStatus, Taxonomy, User};

/// A failure Claude can read and act on; reported as an `isError` tool result, never a protocol error.
#[derive(Debug)]
pub struct ToolError(pub String);

impl ToolError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    pub fn not_found(what: &str, id: impl std::fmt::Display) -> Self {
        Self(format!("No {what} with id {id} exists."))
    }
}

impl From<laravel::Error> for ToolError {
    fn from(error: laravel::Error) -> Self {
        tracing::error!(%error, "MCP tool failed");
        Self(format!("Internal error: {error}"))
    }
}

impl From<spatie_activitylog::Error> for ToolError {
    fn from(error: spatie_activitylog::Error) -> Self {
        tracing::error!(%error, "MCP activity log failed");
        Self(format!("Internal error: {error}"))
    }
}

/// What `Check::slug` accepts, also advertised in the input schemas.
pub const SLUG_PATTERN: &str = "^[a-z0-9]+(-[a-z0-9]+)*$";

pub type ToolResult = Result<Value, ToolError>;

/// Collects argument problems so Claude gets them all at once.
#[derive(Default)]
pub struct Check(Vec<String>);

impl Check {
    pub fn rule(&mut self, ok: bool, message: impl FnOnce() -> String) -> &mut Self {
        if !ok {
            self.0.push(message());
        }
        self
    }

    pub fn not_blank(&mut self, field: &str, value: Option<&str>) -> &mut Self {
        self.rule(value.is_none_or(|v| !v.trim().is_empty()), || {
            format!("`{field}` must not be empty.")
        })
    }

    pub fn max_len(&mut self, field: &str, value: Option<&str>, max: usize) -> &mut Self {
        self.rule(value.is_none_or(|v| v.chars().count() <= max), || {
            format!("`{field}` must be at most {max} characters.")
        })
    }

    pub fn slug(&mut self, field: &str, value: Option<&str>) -> &mut Self {
        self.rule(value.is_none_or(is_slug), || {
            format!("`{field}` must be lowercase letters, digits and single dashes, like `my-first-post`.")
        })
    }

    pub fn range(&mut self, field: &str, value: Option<i64>, min: i64, max: i64) -> &mut Self {
        self.rule(value.is_none_or(|v| (min..=max).contains(&v)), || {
            format!("`{field}` must be between {min} and {max}.")
        })
    }

    pub fn done(&mut self) -> Result<(), ToolError> {
        if self.0.is_empty() {
            return Ok(());
        }
        Err(ToolError(format!("Invalid arguments: {}", self.0.join(" "))))
    }
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .split('-')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// Deserializes a present-but-null field as `Some(None)`, so partial updates can clear a column.
pub fn nullable<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(deserializer).map(Some)
}

pub fn parse_timestamp(field: &str, value: &str) -> Result<laravel::time::Timestamp, ToolError> {
    value.parse().map_err(|_| {
        ToolError(format!(
            "`{field}` must be an RFC 3339 timestamp with offset, like `2026-12-17T09:00:00Z`."
        ))
    })
}

#[derive(Clone, Copy)]
enum Hints {
    ReadOnly,
    Write { idempotent: bool },
    Destructive,
}

impl Hints {
    fn annotations(self, title: &str) -> Value {
        let (read_only, destructive, idempotent) = match self {
            Hints::ReadOnly => (true, false, true),
            Hints::Write { idempotent } => (false, false, idempotent),
            Hints::Destructive => (false, true, true),
        };
        json!({
            "title": title,
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "idempotentHint": idempotent,
            "openWorldHint": false,
        })
    }
}

const READ: Hints = Hints::ReadOnly;
const WRITE: Hints = Hints::Write { idempotent: false };
const IDEMPOTENT: Hints = Hints::Write { idempotent: true };
const DESTRUCTIVE: Hints = Hints::Destructive;

/// Generates `inputSchema` from the argument type and lifts its doc comment into the description.
fn definition<A: JsonSchema>(name: &str, title: &str, hints: Hints) -> Value {
    let mut schema = schemars::generate::SchemaSettings::draft2020_12()
        .with(|settings| {
            settings.meta_schema = None;
            settings.inline_subschemas = true;
        })
        .into_generator()
        .into_root_schema_for::<A>()
        .to_value();
    let object = schema.as_object_mut().expect("tool arguments are objects");
    object.remove("title");
    let description = object.remove("description").unwrap_or_else(|| json!(""));
    object.entry("properties").or_insert_with(|| json!({}));

    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": schema,
        "annotations": hints.annotations(title),
    })
}

fn parse<A: DeserializeOwned>(name: &str, arguments: Value) -> Result<A, ToolError> {
    let arguments = match arguments {
        Value::Null => Value::Object(Map::new()),
        other => other,
    };
    serde_json::from_value(arguments).map_err(|error| {
        ToolError(format!(
            "Invalid arguments for `{name}`: {error}. Check the tool's inputSchema."
        ))
    })
}

macro_rules! tools {
    ($($name:literal => $module:ident::$handler:ident($args:ty), $title:literal, $hints:expr;)*) => {
        /// Every tool's MCP definition, in a stable order.
        pub fn definitions() -> Vec<Value> {
            vec![$(definition::<$args>($name, $title, $hints)),*]
        }

        async fn run(user: &User, name: &str, arguments: Value) -> Option<ToolResult> {
            Some(match name {
                $($name => match parse::<$args>(name, arguments) {
                    Ok(args) => Box::pin($module::$handler(user, args)).await,
                    Err(error) => Err(error),
                },)*
                _ => return None,
            })
        }
    };
}

tools! {
    "get_site_info" => site::get_site_info(site::GetSiteInfo), "Get site info", READ;
    "update_settings" => site::update_settings(site::UpdateSettings), "Update site settings", IDEMPOTENT;
    "list_activity" => site::list_activity(site::ListActivity), "List recent activity", READ;
    "list_posts" => posts::list_posts(posts::ListPosts), "List posts and pages", READ;
    "get_post" => posts::get_post(posts::GetPost), "Get a post or page", READ;
    "create_post" => posts::create_post(posts::CreatePost), "Create a post or page", WRITE;
    "update_post" => posts::update_post(posts::UpdatePost), "Update a post or page", IDEMPOTENT;
    "delete_post" => posts::delete_post(posts::PostId), "Delete a post or page", DESTRUCTIVE;
    "publish_post" => posts::publish_post(posts::PublishPost), "Publish a post or page", IDEMPOTENT;
    "unpublish_post" => posts::unpublish_post(posts::PostId), "Unpublish a post or page", IDEMPOTENT;
    "preview_post" => posts::preview_post(posts::PostId), "Preview a post or page", READ;
    "list_terms" => terms::list_terms(terms::ListTerms), "List categories and tags", READ;
    "create_term" => terms::create_term(terms::CreateTerm), "Create a category or tag", WRITE;
    "update_term" => terms::update_term(terms::UpdateTerm), "Update a category or tag", IDEMPOTENT;
    "delete_term" => terms::delete_term(terms::TermId), "Delete a category or tag", DESTRUCTIVE;
    "list_menus" => menus::list_menus(menus::ListMenus), "List navigation menus", READ;
    "set_menu" => menus::set_menu(menus::SetMenu), "Create or replace a menu", IDEMPOTENT;
    "list_media" => media::list_media(media::ListMedia), "List media", READ;
    "upload_media" => media::upload_media(media::UploadMedia), "Upload media", WRITE;
    "update_media_alt" => media::update_media_alt(media::UpdateMediaAlt), "Update media alt text", IDEMPOTENT;
    "delete_media" => media::delete_media(media::MediaId), "Delete media", DESTRUCTIVE;
    "build_site" => builds::build_site(builds::BuildSite), "Build (and deploy) the static site", WRITE;
    "get_build_status" => builds::get_build_status(builds::GetBuildStatus), "Get build status", READ;
    "list_builds" => builds::list_builds(builds::ListBuilds), "List builds", READ;
}

/// The `get_site_info` payload, shared with the `cms://site` resource.
pub async fn site_info(user: &User) -> ToolResult {
    site::get_site_info(user, site::GetSiteInfo {}).await
}

/// Looks up a tool and runs it. Unknown tools are a protocol error; everything else is a result.
pub async fn call(user: &User, params: Option<Value>) -> Result<Value, RpcError> {
    #[derive(Deserialize)]
    struct Params {
        name: String,
        #[serde(default)]
        arguments: Value,
    }
    let Params { name, arguments } = serde_json::from_value(params.unwrap_or_default())
        .map_err(|error| RpcError::invalid_params(format!("Invalid tools/call params: {error}")))?;

    let outcome = run(user, &name, arguments)
        .await
        .ok_or_else(|| RpcError::invalid_params(format!("Unknown tool: {name}")))?;

    Ok(match outcome {
        Ok(structured) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&structured).unwrap_or_default() }],
            "structuredContent": structured,
            "isError": false,
        }),
        Err(ToolError(message)) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    })
}

/// Implements `JsonSchema` for the models' string enums, which serialize as snake_case strings.
macro_rules! string_enum_schema {
    ($($type:ty => [$($variant:literal),*];)*) => {$(
        impl JsonSchema for $type {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($type).into()
            }

            fn json_schema(_: &mut SchemaGenerator) -> schemars::Schema {
                json_schema!({ "type": "string", "enum": [$($variant),*] })
            }
        }
    )*};
}

string_enum_schema! {
    PostKind => ["post", "page"];
    PostStatus => ["draft", "published"];
    Taxonomy => ["category", "tag"];
    BuildStatus => ["pending", "running", "succeeded", "failed"];
}
