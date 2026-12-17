# Writing content for this CMS

This is a WordPress-style CMS that renders a **static site** (HTML files uploaded to S3).
Nothing you change is public until it is **published** and the site is **built and deployed**.

## Content model

- **Posts** (`kind: post`) are dated articles. They appear on the blog index, in category/tag
  archives and in the feed, at the URL pattern in the `post_permalink` setting
  (default `/{year}/{month}/{slug}/`).
- **Pages** (`kind: page`) are timeless (About, Services, Contact...). They live at `/{slug}/`,
  or `/{parent-slug}/{slug}/` when nested under a `parent_id`. `menu_order` sorts siblings.
  Set the `front_page_id` setting to show a page at `/` instead of the latest posts.
- **Categories** are a post's main sections (few, broad, optionally nested). **Tags** are
  free-form keywords (several per post). Both are passed by name and created when missing.
- **Menus** live at theme locations (`primary` in the header, `footer`). Items link to a `url`
  or to a `post_id`, and may be nested.
- **Media**: upload images with `upload_media` (always with `alt` text), then use the returned
  `url` in Markdown or the `id` as `featured_media_id`.

## Writing the body

- `content` is **Markdown** (CommonMark plus tables, strikethrough, task lists and footnotes).
- The theme prints the title as the page's `<h1>`: never start the body with `# Title`.
  Structure the body with `##` and `###` headings.
- Link to other content with site-relative URLs taken from `get_post`/`list_posts`
  (`permalink`), e.g. `[our services](/services/)`.
- Images: `![Descriptive alt text](/media/12/photo.jpg)`.
- Raw HTML is allowed but keep it minimal; prefer Markdown.

## SEO

- `excerpt`: 1-2 sentences, used in listings and as the fallback meta description.
- `seo.seo_title`: about 50-60 characters, `seo.seo_description`: about 120-160 characters.
- `seo.og_image`: image for social cards (defaults to the featured image).
- Use descriptive slugs: lowercase words joined by dashes.

## Templates

The active theme renders each item with a template. Leave `template` empty for the default;
themes may offer alternatives such as `full-width` or `landing`. Theme templates receive
`site` (settings and menus), `post` (with `content_html`, `categories`, `tags`, `permalink`,
`seo`) and, on listings, `posts` with pagination.

## Workflow

1. `get_site_info` to learn the site, then `list_posts` / `list_terms` to avoid duplicates
   and reuse existing categories.
2. `create_post` (draft) or `update_post`; `preview_post` to check the rendered HTML.
3. `publish_post` when the author agrees (a future `published_at` schedules it).
4. `build_site` with `deploy: true` to put the changes live; `get_build_status` to check.
