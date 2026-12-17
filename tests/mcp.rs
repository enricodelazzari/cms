use app::mcp::stdio;
use app::models::{ApiToken, Post, PostStatus, Taxonomy, Term, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use spatie_activitylog::Activity;

async fn token() -> laravel::Result<(User, String)> {
    let user = User::factory().create().await?;
    let (_, plain) = ApiToken::issue(&user, "Claude").await?;
    Ok((user, plain))
}

async fn rpc(app: &Application, token: &str, method: &str, params: Value) -> Value {
    let response = app
        .post("/api/mcp")
        .token(token)
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .await;
    response.assert_ok();
    let body: Value = response.json();
    assert!(body.get("error").is_none(), "{method} failed: {body}");
    body["result"].clone()
}

async fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> Value {
    let result = rpc(
        app,
        token,
        "tools/call",
        json!({ "name": tool, "arguments": arguments }),
    )
    .await;
    assert_eq!(
        result["isError"], false,
        "{tool} failed: {}",
        result["content"][0]["text"]
    );
    result["structuredContent"].clone()
}

#[laravel::test]
async fn initialize_negotiates_the_protocol_version(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;

    let result = rpc(
        &app,
        &token,
        "initialize",
        json!({
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" },
        }),
    )
    .await;
    assert_eq!(result["protocolVersion"], "2025-03-26");
    assert_eq!(result["serverInfo"]["name"], "cms");
    assert!(result["capabilities"]["tools"].is_object());
    assert!(result["capabilities"]["resources"].is_object());
    assert!(result["capabilities"]["prompts"].is_object());

    let latest = rpc(&app, &token, "initialize", json!({ "protocolVersion": "2099-01-01" })).await;
    assert_eq!(latest["protocolVersion"], "2025-06-18");

    app.post("/api/mcp")
        .token(&token)
        .header("mcp-protocol-version", "2025-06-18")
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);
    Ok(())
}

#[laravel::test]
async fn the_endpoint_requires_a_valid_token(app: Application) -> laravel::Result<()> {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });

    app.post("/api/mcp")
        .json(request.clone())
        .await
        .assert_status(401)
        .assert_header("www-authenticate", "Bearer");
    app.post("/api/mcp")
        .token("cms_wrong")
        .json(request.clone())
        .await
        .assert_status(401);

    let (_, token) = token().await?;
    app.post("/api/mcp")
        .token(&token)
        .json(request)
        .await
        .assert_ok()
        .assert_json(json!({ "result": {} }));
    let used = ApiToken::query().first().await?.unwrap();
    assert!(used.last_used_at.is_some());
    Ok(())
}

#[laravel::test]
async fn foreign_origins_and_get_requests_are_rejected(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;
    app.post("/api/mcp")
        .token(&token)
        .header("origin", "http://evil.test")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_status(403);
    app.get("/api/mcp").token(&token).await.assert_status(405);
    Ok(())
}

#[laravel::test]
async fn tools_are_listed_with_schemas(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;
    let result = rpc(&app, &token, "tools/list", json!({})).await;
    let tools = result["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();

    for expected in [
        "get_site_info",
        "update_settings",
        "list_posts",
        "get_post",
        "create_post",
        "update_post",
        "delete_post",
        "publish_post",
        "unpublish_post",
        "preview_post",
        "list_terms",
        "create_term",
        "update_term",
        "delete_term",
        "list_menus",
        "set_menu",
        "list_media",
        "upload_media",
        "update_media_alt",
        "delete_media",
        "build_site",
        "get_build_status",
        "list_builds",
        "list_activity",
    ] {
        assert!(names.contains(&expected), "missing tool {expected}");
    }
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{}", tool["name"]);
        assert!(!tool["description"].as_str().unwrap().is_empty(), "{}", tool["name"]);
    }
    let create = tools.iter().find(|tool| tool["name"] == "create_post").unwrap();
    assert_eq!(create["inputSchema"]["required"], json!(["title"]));
    assert_eq!(create["annotations"]["readOnlyHint"], false);
    Ok(())
}

#[laravel::test]
async fn posts_can_be_created_updated_and_published(app: Application) -> laravel::Result<()> {
    let (user, token) = token().await?;

    let created = call(
        &app,
        &token,
        "create_post",
        json!({
            "title": "Hello MCP",
            "content": "## Intro\n\nWritten by Claude.",
            "excerpt": "A first post.",
            "categories": ["News"],
            "tags": ["Rust", "MCP"],
            "seo": { "seo_title": "Hello from MCP" },
        }),
    )
    .await;
    let id = created["id"].as_i64().unwrap();
    assert_eq!(created["slug"], "hello-mcp");
    assert_eq!(created["status"], "draft");
    assert_eq!(created["categories"][0]["name"], "News");
    assert_eq!(created["tags"].as_array().unwrap().len(), 2);
    assert_eq!(created["seo"]["seo_title"], "Hello from MCP");
    assert_eq!(created["author_id"], user.id);

    let fetched = call(&app, &token, "get_post", json!({ "slug": "hello-mcp" })).await;
    assert_eq!(fetched["id"], id);
    assert_eq!(fetched["content"], "## Intro\n\nWritten by Claude.");
    assert!(fetched["permalink"].as_str().unwrap().contains("hello-mcp"));

    let updated = call(
        &app,
        &token,
        "update_post",
        json!({ "id": id, "title": "Hello again", "tags": ["Rust"], "excerpt": null }),
    )
    .await;
    assert_eq!(updated["title"], "Hello again");
    assert_eq!(updated["slug"], "hello-mcp");
    assert_eq!(updated["excerpt"], Value::Null);
    assert_eq!(updated["tags"].as_array().unwrap().len(), 1);
    assert_eq!(updated["categories"][0]["name"], "News");

    let published = call(&app, &token, "publish_post", json!({ "id": id })).await;
    assert_eq!(published["status"], "published");
    assert_eq!(published["live"], true);
    assert_eq!(published["scheduled"], false);

    let post = Post::find_or_fail(id).await?;
    assert_eq!(post.status, PostStatus::Published);
    assert!(post.published_at.is_some());

    let listed = call(
        &app,
        &token,
        "list_posts",
        json!({ "status": "published", "term": "news" }),
    )
    .await;
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["items"][0]["id"], id);

    let events: Vec<String> = Activity::query()
        .get()
        .await?
        .into_iter()
        .filter_map(|activity| activity.event)
        .collect();
    assert_eq!(events, ["created", "updated", "published"]);
    let activity = call(&app, &token, "list_activity", json!({ "limit": 1 })).await;
    assert_eq!(activity["items"][0]["event"], "published");
    assert_eq!(activity["items"][0]["causer_id"], user.id.to_string());
    Ok(())
}

#[laravel::test]
async fn terms_are_reused_or_created_by_name(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;
    let existing = create!(Term {
        taxonomy: Taxonomy::Tag,
        name: "Rust Lang"
    })
    .await?;

    let post = call(
        &app,
        &token,
        "create_post",
        json!({ "title": "Tagged", "tags": ["rust-lang", "Brand New"], "categories": ["Guides"] }),
    )
    .await;
    let tag_ids: Vec<i64> = post["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_i64().unwrap())
        .collect();
    assert!(tag_ids.contains(&existing.id));
    assert_eq!(Term::query().filter(Term::taxonomy.eq(Taxonomy::Tag)).count().await?, 2);
    assert_eq!(Term::query().filter(Term::name.eq("Guides")).count().await?, 1);

    let terms = call(&app, &token, "list_terms", json!({ "taxonomy": "tag" })).await;
    assert_eq!(terms["items"].as_array().unwrap().len(), 2);
    assert_eq!(terms["items"][0]["posts"], 1);
    Ok(())
}

#[laravel::test]
async fn invalid_arguments_are_tool_errors(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;

    let missing = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "create_post", "arguments": { "content": "x" } }),
    )
    .await;
    assert_eq!(missing["isError"], true);
    assert!(missing["content"][0]["text"].as_str().unwrap().contains("title"));

    let invalid = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "create_post", "arguments": { "title": "x", "slug": "Not A Slug", "kind": "story" } }),
    )
    .await;
    assert_eq!(invalid["isError"], true);

    let bad_slug = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "create_post", "arguments": { "title": "x", "slug": "Not A Slug" } }),
    )
    .await;
    assert!(bad_slug["content"][0]["text"].as_str().unwrap().contains("`slug`"));

    let missing_post = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "get_post", "arguments": { "id": 999 } }),
    )
    .await;
    assert_eq!(missing_post["isError"], true);
    assert_eq!(Post::query().count().await?, 0);

    let response = app
        .post("/api/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "nope" } }))
        .await;
    response
        .assert_ok()
        .assert_json(json!({ "id": 7, "error": { "code": -32602 } }));
    Ok(())
}

#[laravel::test]
async fn menus_link_to_posts(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;
    let about = call(&app, &token, "create_post", json!({ "title": "About", "kind": "page" })).await;

    let menu = call(
        &app,
        &token,
        "set_menu",
        json!({
            "location": "primary",
            "items": [
                { "label": "Home", "url": "/" },
                { "label": "About", "post_id": about["id"], "children": [{ "label": "Blog", "url": "/blog/" }] },
            ],
        }),
    )
    .await;
    assert_eq!(menu["name"], "Primary");
    assert_eq!(menu["items"][1]["url"], about["permalink"]);
    assert_eq!(menu["items"][1]["children"][0]["label"], "Blog");

    call(&app, &token, "set_menu", json!({ "location": "primary", "items": [] })).await;
    let menus = call(&app, &token, "list_menus", json!({})).await;
    assert_eq!(menus["items"].as_array().unwrap().len(), 1);
    assert_eq!(menus["items"][0]["items"], json!([]));
    Ok(())
}

#[laravel::test]
async fn settings_resources_and_prompts(app: Application) -> laravel::Result<()> {
    let (_, token) = token().await?;

    let updated = call(
        &app,
        &token,
        "update_settings",
        json!({ "title": "Claude's Site", "custom": { "accent": "#0ea5e9" } }),
    )
    .await;
    assert_eq!(updated["settings"]["title"], "Claude's Site");
    assert_eq!(updated["custom"]["accent"], "#0ea5e9");
    let rejected = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "update_settings", "arguments": { "post_permalink": "/{year}/" } }),
    )
    .await;
    assert_eq!(rejected["isError"], true);

    let info = call(&app, &token, "get_site_info", json!({})).await;
    assert_eq!(info["settings"]["title"], "Claude's Site");
    assert!(info["guide"].as_str().unwrap().contains("Markdown"));

    let post = call(
        &app,
        &token,
        "create_post",
        json!({ "title": "Doc", "content": "Body", "tags": ["A"] }),
    )
    .await;
    let uri = format!("cms://posts/{}", post["id"]);
    let listed = rpc(&app, &token, "resources/list", json!({})).await;
    assert!(
        listed["resources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["uri"] == uri.as_str())
    );
    let read = rpc(&app, &token, "resources/read", json!({ "uri": uri })).await;
    let text = read["contents"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("---\nid: "));
    assert!(text.contains("title: \"Doc\"") && text.contains("tags: [\"A\"]") && text.ends_with("---\n\nBody\n"));

    let templates = rpc(&app, &token, "resources/templates/list", json!({})).await;
    assert_eq!(templates["resourceTemplates"][0]["uriTemplate"], "cms://posts/{id}");

    let prompts = rpc(&app, &token, "prompts/list", json!({})).await;
    assert_eq!(prompts["prompts"].as_array().unwrap().len(), 3);
    let prompt = rpc(
        &app,
        &token,
        "prompts/get",
        json!({ "name": "seo_review", "arguments": { "post_id": post["id"].to_string() } }),
    )
    .await;
    assert!(
        prompt["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("Body")
    );
    Ok(())
}

#[laravel::test]
async fn the_stdio_transport_answers_line_by_line(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"create_post","arguments":{"title":"From stdio"}}}"#,
        "\n",
        "not json\n",
    );
    let mut output = Vec::new();
    stdio::serve(&user, input.as_bytes(), &mut output).await?;

    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(lines[1]["id"], 2);
    assert_eq!(lines[1]["result"]["structuredContent"]["author_id"], user.id);
    assert_eq!(lines[2]["error"]["code"], -32700);
    assert_eq!(Post::query().count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn mcp_token_prints_a_token_and_config(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.command(&format!("mcp:token --email={}", user.email))
        .await
        .assert_successful()
        .assert_output_contains("claude mcp add --transport http cms")
        .assert_output_contains("mcp:serve --token=cms_");
    assert_eq!(ApiToken::query().count().await?, 1);
    Ok(())
}
