//! Streamable HTTP transport: `POST /api/mcp` with JSON responses, authenticated by API token.

use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::Value;

use crate::mcp::protocol::{PARSE_ERROR, RpcError, SUPPORTED_PROTOCOL_VERSIONS};
use crate::mcp::server;
use crate::models::{ApiToken, User};

/// Authenticates `Authorization: Bearer <token>` against `api_tokens`, recording its use.
#[singleton]
pub struct McpTokens;

impl RequestGuard for McpTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let Some(plain) = request.bearer_token().map(str::to_owned) else {
            return Err(challenge());
        };
        let Some(mut token) = ApiToken::find_by_plain(&plain).await? else {
            return Err(challenge());
        };
        update!(token {
            last_used_at: laravel::now()
        })
        .await?;
        User::find(token.user_id).await?.map(Some).ok_or_else(challenge)
    }
}

fn challenge() -> laravel::Error {
    laravel::abort(401).with_header("WWW-Authenticate", "Bearer")
}

pub async fn handle(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    if let Some(origin) = request.header("origin")
        && !same_origin(origin, &laravel::config().app.url)
    {
        return Err(laravel::abort_with(403, "Origin not allowed"));
    }
    if let Some(version) = request.header("mcp-protocol-version")
        && !SUPPORTED_PROTOCOL_VERSIONS.contains(&version)
    {
        return Err(laravel::abort_with(
            400,
            format!("Unsupported MCP-Protocol-Version: {version}"),
        ));
    }

    let body = request.content().map_or(&[][..], |body| &body[..]);
    let message: Value = match serde_json::from_slice(body) {
        Ok(message) => message,
        Err(error) => {
            let error = RpcError::new(PARSE_ERROR, format!("Parse error: {error}"));
            let body = crate::mcp::protocol::Response::error(Value::Null, error);
            return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
        }
    };
    Ok(match server::handle(&user, message).await {
        Some(response) => Json(response).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    })
}

/// This server never opens an SSE stream, so `GET /api/mcp` is not allowed.
pub async fn stream() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.with_header("allow", "POST")
}

/// DNS-rebinding protection: browsers send `Origin`, which must be the app's own.
fn same_origin(origin: &str, app_url: &str) -> bool {
    let origin_of = |url: &str| {
        let url = url.trim_end_matches('/');
        let path_start = url.find("://").map_or(0, |scheme| scheme + 3);
        let end = url[path_start..]
            .find('/')
            .map_or(url.len(), |slash| path_start + slash);
        url[..end].to_ascii_lowercase()
    };
    origin_of(origin) == origin_of(app_url)
}

#[cfg(test)]
mod tests {
    use super::same_origin;

    #[test]
    fn origins_must_match_the_app_url() {
        assert!(same_origin("http://localhost:8000", "http://localhost:8000"));
        assert!(same_origin("https://CMS.example.com", "https://cms.example.com/admin"));
        assert!(!same_origin("http://evil.test", "http://localhost:8000"));
        assert!(!same_origin("http://localhost:9999", "http://localhost:8000"));
    }
}
