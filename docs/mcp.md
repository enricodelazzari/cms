# MCP server

The CMS's primary interface is a [Model Context Protocol](https://modelcontextprotocol.io)
server. Connect Claude to it and ask it to write posts, build pages and menus, upload images
and publish the static site.

- Protocol revision `2025-06-18` (older clients asking for `2025-03-26` or `2024-11-05` get
  their version echoed back).
- Two transports share one dispatcher (`src/mcp/server.rs`):
  - **Streamable HTTP**: `POST {APP_URL}/api/mcp`, JSON responses (no SSE), `202` for
    notifications, `GET` answers `405`.
  - **stdio**: `cms mcp:serve`, newline-delimited JSON-RPC on stdin/stdout. Logs go to
    stderr; keep `LOG_CHANNEL` off `stdout`.
- Every change made through a tool is written to the activity log
  (`spatie-laravel-activitylog`, log name `mcp`) with the token's user as causer and the
  changed fields.

## Setup

### 1. Issue a token

```shell
laravel mcp:token --email=admin@example.com --name="Claude"
```

The command prints the token once (only its SHA-256 hash is stored in `api_tokens`) followed by
ready-to-paste configuration for Claude Code and Claude Desktop. Changes made with the token
are attributed to that user.

### 2a. Claude Code (HTTP)

```shell
claude mcp add --transport http cms https://cms.example.com/api/mcp \
  --header "Authorization: Bearer cms_..."
```

The server must be reachable from where Claude Code runs (`laravel serve` locally). Requests
without a valid token get `401` with `WWW-Authenticate: Bearer`. Browser requests whose
`Origin` is not `APP_URL` are refused with `403` (DNS-rebinding protection), and an unknown
`MCP-Protocol-Version` header gets `400`.

### 2b. Claude Desktop (stdio)

Claude Desktop starts the server itself. Add to `claude_desktop_config.json` (the snippet
printed by `mcp:token` already contains your paths):

```json
{
  "mcpServers": {
    "cms": {
      "command": "sh",
      "args": ["-c", "cd '/path/to/cms' && exec '/path/to/cms/target/release/cms' mcp:serve --token=cms_..."]
    }
  }
}
```

The `cd` makes the binary find its `.env`. For local use you may pass `--email=admin@example.com`
instead of `--token`. Claude Code can use stdio too:

```shell
claude mcp add cms -- sh -c "cd /path/to/cms && exec ./target/release/cms mcp:serve --token=cms_..."
```

## Tools

Arguments are validated: unknown fields, wrong types, missing required fields and rule
violations (lengths, slug format, ranges, missing related records) come back as a tool result
with `isError: true` and a message Claude can act on. Successful results contain the
pretty-printed JSON as a text block and the same object as `structuredContent`. Each tool has
a JSON Schema `inputSchema` and `annotations` (`readOnlyHint`, `destructiveHint`,
`idempotentHint`). In update tools, omitted fields are left alone and `null` clears nullable
fields. Dates are RFC 3339 (`2026-12-17T09:00:00Z`).

### Site

| Tool | Arguments | Does |
| --- | --- | --- |
| `get_site_info` | — | Settings, content counts, menu locations, last build, the current user and the writing guide. Call it first. |
| `update_settings` | `title`, `tagline`, `base_url`, `language`, `theme`, `posts_per_page`, `front_page_id`, `post_permalink`, `custom` | Partial update of site settings; `custom` stores theme options. |
| `list_activity` | `limit`, `subject_type`, `subject_id`, `event` | Recent activity log entries, newest first, with causer and changed fields. |

### Content (posts and pages)

| Tool | Arguments | Does |
| --- | --- | --- |
| `list_posts` | `kind`, `status`, `term`, `search`, `page`, `per_page` | Paginated list without bodies; `term` is a category or tag name/slug. |
| `get_post` | `id` or `slug` (+ `kind`) | Full item: Markdown `content`, categories, tags, SEO, `permalink` and absolute `url`. |
| `create_post` | `title`*, `content`, `kind`, `slug`, `excerpt`, `status`, `published_at`, `categories`, `tags`, `parent_id`, `menu_order`, `template`, `featured_media_id`, `seo` | Creates a draft (or published item). Categories/tags are names, created when missing. |
| `update_post` | `id`*, any field of `create_post` except `kind`/`status` | Partial update; `categories`/`tags` replace that taxonomy's set. |
| `delete_post` | `id`* | Deletes permanently (child pages become top-level). |
| `publish_post` | `id`*, `published_at` | Publishes now or at a date (`scheduled: true` when in the future). |
| `unpublish_post` | `id`* | Back to draft. |
| `preview_post` | `id`* | HTML rendered by the active theme (`crate::publishing::preview`). |

`seo` is `{ seo_title, seo_description, og_image, canonical_url, noindex, custom }`; only
pages may have a `parent_id`.

### Taxonomy

| Tool | Arguments | Does |
| --- | --- | --- |
| `list_terms` | `taxonomy`, `search` | Categories/tags with the number of posts using each. |
| `create_term` | `taxonomy`*, `name`*, `slug`, `description`, `parent_id` | Creates a term (duplicates by name are refused). |
| `update_term` | `id`*, `name`, `slug`, `description`, `parent_id` | Partial update. |
| `delete_term` | `id`* | Deletes and detaches from posts. |

### Menus

| Tool | Arguments | Does |
| --- | --- | --- |
| `list_menus` | — | All menus with nested items. |
| `set_menu` | `location`*, `name`, `items`* | Creates or replaces the menu at a location. Each item has `label` and either `url` or `post_id` (resolved to the permalink), plus `children` (3 levels max). |

### Media

| Tool | Arguments | Does |
| --- | --- | --- |
| `list_media` | `page`, `per_page` | Media library with URLs and conversions. |
| `upload_media` | `data` (base64, data URLs accepted) or `url`, `file_name`, `alt` | Stores a file (20 MB max) via `crate::media`. |
| `update_media_alt` | `id`*, `alt`* | Changes alt text. |
| `delete_media` | `id`* | Deletes the file and its conversions. |

### Publishing

| Tool | Arguments | Does |
| --- | --- | --- |
| `build_site` | `deploy` | Renders the static site (`crate::publishing::build`), uploading it when `deploy` is true. |
| `get_build_status` | `id` | One build (latest when omitted) with counters and log. |
| `list_builds` | `limit` | Recent builds without logs. |

## Resources

| URI | Type | Content |
| --- | --- | --- |
| `cms://site` | JSON | Same as `get_site_info` without the guide. |
| `cms://theme/guide` | Markdown | How to write content for this CMS (`src/mcp/guide.md`). |
| `cms://posts/{id}` | Markdown | The body with front matter (title, status, permalink, terms, SEO). Also a resource template; the 100 most recently updated items are listed by `resources/list`. |

## Prompts

| Prompt | Arguments | Purpose |
| --- | --- | --- |
| `write_blog_post` | `topic`*, `tone`, `length` (`short`/`medium`/`long`) | Research the site and draft an SEO-ready post. |
| `plan_site` | `description`*, `pages` | Settings, core pages, front page, menus and categories for a new site. |
| `seo_review` | `post_id`* | Review an item's SEO and readability and offer fixes. |

## Code map

| File | Role |
| --- | --- |
| `src/mcp/protocol.rs` | JSON-RPC types, error codes, version negotiation. |
| `src/mcp/server.rs` | Dispatcher (`handle`, `handle_text`), batches, `initialize`. |
| `src/mcp/http.rs` | `McpTokens` request guard and the HTTP handler. |
| `src/mcp/stdio.rs` | stdio loop (generic over reader/writer, used by `mcp:serve`). |
| `src/mcp/tools/` | Tool registry (`tools!` in `mod.rs`) and one module per domain. |
| `src/mcp/resources.rs`, `src/mcp/prompts.rs` | Resources and prompts. |
| `src/mcp/audit.rs` | Activity log entries and field diffs. |
| `src/console/mcp.rs` | `mcp:serve` and `mcp:token`. |

To add a tool, write an argument struct deriving `Deserialize` and `JsonSchema` (its doc
comment becomes the description), an `async fn(&User, Args) -> ToolResult`, and register it in
the `tools!` list.
