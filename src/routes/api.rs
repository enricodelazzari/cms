use laravel::auth::Authenticate;
use laravel::prelude::*;
use serde_json::json;

use crate::mcp;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route
        .post("/mcp", mcp::http::handle)
        .middleware(Authenticate::via::<mcp::http::McpTokens>());
    route.get("/mcp", mcp::http::stream);
}
