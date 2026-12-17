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

The active theme (`themes/<name>/`, minijinja) renders each item. Leave `template` empty for
the default; a value `wide` selects `page-wide.html` if the theme has it (the default theme
does). Missing templates fall back to `themes/default`.

Context available to theme authors:

- Everywhere: `site` (all settings incl. custom keys, `base_url`, `feed_url`),
  `menus.<location>` (`label`, `url`, absolute `href`, `children`), `categories`, `tags`,
  `recent_posts` (5), `seo` (`title`, `description`, `canonical`, `og_image`, `og_type`,
  `noindex`), `page_type` (`home|single|page|archive|404`), `generated_at`.
- A post object: `id, kind, title, slug, path, url, excerpt, status, is_draft, template,
  parent_id, menu_order, content_html` (main item only), `published_at`, `updated_at`,
  `categories`, `tags`, `featured_image` (`id, url, alt, mime_type, conversions`), `meta`
  (the custom SEO map).
- A term object: `id, taxonomy, name, slug, description, parent_id, path, url, count`.
- `single.html`: `post`, `previous_post`, `next_post`. `page.html`: `page` (= `post`),
  `children`. `index.html` and `archive.html`: `posts`, `pagination` (`current, total,
  per_page, total_items, prev_url, next_url, pages[]`), `term` on archives.
- Helpers: `url(path)` absolute URL, `asset(path)` theme asset URL,
  `date(ts, format="%B %-d, %Y")`, plus the `tojson` and `urlencode` filters.

Site-relative links and images in Markdown (`/media/1/photo.png`, `/about/`) are made
absolute against `base_url` when rendered.

## Workflow

1. `get_site_info` to learn the site, then `list_posts` / `list_terms` to avoid duplicates
   and reuse existing categories.
2. `create_post` (draft) or `update_post`; `preview_post` to check the rendered HTML.
3. `publish_post` when the author agrees (a future `published_at` schedules it).
4. `build_site` with `deploy: true` to put the changes live; `get_build_status` to check.
