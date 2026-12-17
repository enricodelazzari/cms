//! The transport-independent dispatcher: one JSON-RPC message (or batch) in, the response out.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::mcp::protocol::{
    INVALID_REQUEST, METHOD_NOT_FOUND, Message, PARSE_ERROR, Response, RpcError, negotiate_version,
};
use crate::mcp::{prompts, resources, tools};
use crate::models::User;

const INSTRUCTIONS: &str = "This server manages a WordPress-style CMS that publishes a static site. \
Start with `get_site_info` (it includes the writing guide). Content is Markdown. New posts and pages \
are drafts: publish them with `publish_post` only when the user agrees, then run `build_site` with \
`deploy: true` to put changes live.";

/// Handles raw JSON text, as read from stdio or an HTTP body. Returns `None` when there is
/// nothing to send back (notifications and client responses).
pub async fn handle_text(user: &User, text: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(text) {
        Ok(message) => handle(user, message).await,
        Err(error) => Some(rpc_error(
            Value::Null,
            RpcError::new(PARSE_ERROR, format!("Parse error: {error}")),
        )),
    }
}

/// Handles one message or a batch (an array of messages).
pub async fn handle(user: &User, message: Value) -> Option<Value> {
    let Value::Array(batch) = message else {
        return handle_one(user, message).await.map(to_value);
    };
    if batch.is_empty() {
        return Some(rpc_error(Value::Null, RpcError::new(INVALID_REQUEST, "Empty batch")));
    }
    let mut responses = Vec::new();
    for message in batch {
        responses.extend(handle_one(user, message).await.map(to_value));
    }
    (!responses.is_empty()).then(|| Value::Array(responses))
}

async fn handle_one(user: &User, message: Value) -> Option<Response> {
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let message = match serde_json::from_value::<Message>(message) {
        Ok(message) if message.jsonrpc == "2.0" => message,
        _ => {
            return Some(Response::error(
                id,
                RpcError::new(INVALID_REQUEST, "Invalid JSON-RPC 2.0 message"),
            ));
        }
    };
    if !message.is_request() {
        if let Some(method) = &message.method {
            tracing::debug!(method, "MCP notification");
        }
        return None;
    }
    let (Some(id), Some(method)) = (message.id, message.method) else {
        unreachable!("requests have an id and a method")
    };
    Some(Response::new(id, dispatch(user, &method, message.params).await))
}

async fn dispatch(user: &User, method: &str, params: Option<Value>) -> Result<Value, RpcError> {
    match method {
        "initialize" => Ok(initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::definitions() })),
        "tools/call" => tools::call(user, params).await,
        "resources/list" => resources::list().await,
        "resources/templates/list" => Ok(resources::templates()),
        "resources/read" => resources::read(user, params).await,
        "prompts/list" => Ok(prompts::list()),
        "prompts/get" => prompts::get(params).await,
        _ => Err(RpcError::new(METHOD_NOT_FOUND, format!("Method not found: {method}"))),
    }
}

fn initialize(params: Option<Value>) -> Value {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Params {
        protocol_version: Option<String>,
    }
    let requested = params
        .and_then(|params| parse::<Params>(params).ok())
        .and_then(|p| p.protocol_version);
    json!({
        "protocolVersion": negotiate_version(requested.as_deref()),
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false },
            "prompts": { "listChanged": false },
        },
        "serverInfo": {
            "name": "cms",
            "title": "Static CMS",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": INSTRUCTIONS,
    })
}

fn parse<T: DeserializeOwned>(params: Value) -> Result<T, serde_json::Error> {
    serde_json::from_value(params)
}

fn rpc_error(id: Value, error: RpcError) -> Value {
    to_value(Response::error(id, error))
}

fn to_value(response: Response) -> Value {
    serde_json::to_value(response).expect("responses serialize")
}
