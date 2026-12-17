use std::collections::{BTreeMap, HashMap};

use laravel::time::Timestamp;
use minijinja::Value;
use minijinja::value::Serde;
use serde_json::{Map, json};

use super::markdown;
use super::permalinks::{self, Permalinks};
use super::theme::{Theme, absolute_url};
use crate::media::{self, MediaItem};
use crate::models::{Menu, MenuItem, Post, PostKind, PostStatus, Setting, SiteSettings, Taxonomy, Term};

const FEED_SIZE: usize = 20;
const EXCERPT_LENGTH: usize = 160;

/// Every file of the generated site, keyed by its path relative to the site root.
pub type SiteFiles = BTreeMap<String, Vec<u8>>;

/// A snapshot of everything the generator needs, loaded once per build or preview.
pub struct Site {
    pub settings: SiteSettings,
    options: Map<String, serde_json::Value>,
    /// Published posts, newest first.
    posts: Vec<Post>,
    /// Every page, published or not, by id.
    pages: HashMap<i64, Post>,
    terms: Vec<Term>,
    menus: BTreeMap<String, Vec<MenuItem>>,
    media: HashMap<i64, MediaItem>,
    pub theme: Theme,
}

impl Site {
    pub async fn load() -> laravel::Result<Self> {
        let settings = SiteSettings::load().await?;
        let mut options = Map::new();
        for setting in Setting::all().await? {
            options.insert(setting.key, setting.value);
        }

        let mut posts = Vec::new();
        let mut pages = HashMap::new();
        let content = Post::query().with(Post::terms).get().await?;
        for post in content {
            match post.kind {
                PostKind::Post if post.is_published() => posts.push(post),
                PostKind::Post => {}
                PostKind::Page => {
                    pages.insert(post.id, post);
                }
            }
        }
        posts.sort_by(|a, b| {
            permalinks::date_of(b)
                .cmp(&permalinks::date_of(a))
                .then(b.id.cmp(&a.id))
        });

        let mut terms = Term::all().await?;
        terms.sort_by_key(|term| term.name.to_lowercase());
        let menus = Menu::all()
            .await?
            .into_iter()
            .map(|menu| (menu.location, menu.items.0))
            .collect();

        let mut media = HashMap::new();
        for id in posts
            .iter()
            .chain(pages.values())
            .filter_map(|post| post.featured_media_id)
        {
            if let Some(item) = media::find(id).await? {
                media.insert(id, item);
            }
        }

        let theme = Theme::load(&settings.theme, &settings.base_url);
        Ok(Self {
            settings,
            options,
            posts,
            pages,
            terms,
            menus,
            media,
            theme,
        })
    }

    pub fn permalink(&self, post: &Post) -> String {
        Permalinks {
            settings: &self.settings,
            pages: &self.pages,
        }
        .post(post)
    }

    /// Renders every HTML page, feed, sitemap and theme asset of the site.
    pub async fn render(&self) -> laravel::Result<(SiteFiles, usize)> {
        let mut pages = BTreeMap::new();

        let front_page = self.settings.front_page_id.and_then(|id| self.published_page(id));
        match front_page {
            Some(page) => {
                pages.insert("/".to_owned(), self.render_post(page)?);
            }
            None => self.render_listing(&mut pages, "/", &self.posts, None)?,
        }
        for post in &self.posts {
            pages.insert(self.permalink(post), self.render_post(post)?);
        }
        for page in self.published_pages() {
            pages.insert(self.permalink(page), self.render_post(page)?);
        }
        if front_page.is_some() && !pages.contains_key("/blog/") {
            self.render_listing(&mut pages, "/blog/", &self.posts, None)?;
        }
        for term in &self.terms {
            let posts: Vec<Post> = self.posts_in(term).cloned().collect();
            if !posts.is_empty() {
                self.render_listing(&mut pages, &permalinks::term(term), &posts, Some(term))?;
            }
        }

        let rendered = pages.len();
        let mut files: SiteFiles = pages
            .iter()
            .map(|(path, html)| (permalinks::file_for(path), html.clone().into_bytes()))
            .collect();
        files.insert(
            "404.html".into(),
            self.render_template("404.html", self.context("404", None))?
                .into_bytes(),
        );
        files.insert("feed.xml".into(), self.feed().into_bytes());
        files.insert("sitemap.xml".into(), self.sitemap(pages.keys()).into_bytes());
        files.insert("robots.txt".into(), self.robots().into_bytes());
        for (path, bytes) in self.theme.assets().await? {
            files.insert(format!("assets/{path}"), bytes);
        }
        for file in media::export_files().await? {
            files.insert(file.path.trim_start_matches('/').to_owned(), file.bytes);
        }

        Ok((files, rendered + 1))
    }

    /// Renders one post or page with its theme template, whatever its status.
    pub fn render_post(&self, post: &Post) -> laravel::Result<String> {
        let view = self.post_view(post, true);
        let (page_type, default_template) = match post.kind {
            PostKind::Post => ("single", "single.html"),
            PostKind::Page => ("page", "page.html"),
        };
        let template = post
            .template
            .as_deref()
            .filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .map(|name| format!("page-{name}.html"))
            .filter(|name| self.theme.has_template(name))
            .unwrap_or_else(|| default_template.to_owned());

        let mut context = self.context(page_type, Some(self.seo_for(post, &view)));
        context.insert("post".into(), view.clone());
        if post.kind == PostKind::Page {
            context.insert("page".into(), view);
            context.insert("children".into(), self.children_of(post).into());
        } else {
            let index = self.posts.iter().position(|other| other.id == post.id);
            let newer = index.and_then(|i| i.checked_sub(1)).and_then(|i| self.posts.get(i));
            let older = index.and_then(|i| self.posts.get(i + 1));
            context.insert("next_post".into(), newer.map(|p| self.post_view(p, false)).into());
            context.insert("previous_post".into(), older.map(|p| self.post_view(p, false)).into());
        }

        self.render_template(&template, context)
    }

    fn render_listing(
        &self,
        pages: &mut BTreeMap<String, String>,
        base: &str,
        posts: &[Post],
        term: Option<&Term>,
    ) -> laravel::Result<()> {
        let per_page = self.settings.posts_per_page.max(1) as usize;
        let total = posts.len().div_ceil(per_page).max(1);
        let (page_type, template) = match term {
            Some(_) => ("archive", "archive.html"),
            None => ("home", "index.html"),
        };

        for number in 1..=total {
            let path = permalinks::paged(base, number);
            let chunk = posts.chunks(per_page).nth(number - 1).unwrap_or_default();
            let views: Vec<serde_json::Value> = chunk.iter().map(|post| self.post_view(post, false)).collect();

            let title = match (term, number) {
                (Some(term), _) => format!("{} – {}", term.name, self.settings.title),
                (None, 1) if base == "/" => self.settings.title.clone(),
                (None, _) => format!("Blog – {}", self.settings.title),
            };
            let description = term
                .and_then(|term| term.description.clone())
                .unwrap_or_else(|| self.settings.tagline.clone());
            let seo = json!({
                "title": title,
                "description": description,
                "canonical": self.url(&path),
                "og_image": null,
                "og_type": "website",
                "noindex": false,
            });

            let mut context = self.context(page_type, Some(seo));
            context.insert("posts".into(), views.into());
            context.insert(
                "pagination".into(),
                pagination(base, number, total, per_page, posts.len(), self),
            );
            context.insert("term".into(), term.map(|term| self.term_view(term)).into());
            pages.insert(path, self.render_template(template, context)?);
        }
        Ok(())
    }

    fn render_template(&self, template: &str, context: Map<String, serde_json::Value>) -> laravel::Result<String> {
        self.theme
            .render(template, Value::from(Serde(serde_json::Value::Object(context))))
    }

    fn context(&self, page_type: &str, seo: Option<serde_json::Value>) -> Map<String, serde_json::Value> {
        let mut site = self.options.clone();
        if let serde_json::Value::Object(typed) = json!(self.settings) {
            site.extend(typed);
        }
        site.insert("base_url".into(), self.settings.base_url.trim_end_matches('/').into());
        site.insert("feed_url".into(), self.url("/feed.xml").into());

        let menus: Map<String, serde_json::Value> = self
            .menus
            .iter()
            .map(|(location, items)| (location.clone(), self.menu_view(items)))
            .collect();
        let seo = seo.unwrap_or_else(|| {
            json!({
                "title": format!("Page not found – {}", self.settings.title),
                "description": self.settings.tagline,
                "canonical": null,
                "og_image": null,
                "og_type": "website",
                "noindex": true,
            })
        });

        let mut context = Map::new();
        context.insert("site".into(), site.into());
        context.insert("menus".into(), menus.into());
        context.insert("categories".into(), self.taxonomy_view(Taxonomy::Category));
        context.insert("tags".into(), self.taxonomy_view(Taxonomy::Tag));
        context.insert(
            "recent_posts".into(),
            self.posts.iter().take(5).map(|p| self.post_view(p, false)).collect(),
        );
        context.insert("seo".into(), seo);
        context.insert("page_type".into(), page_type.into());
        context.insert(
            "generated_at".into(),
            Timestamp::from(laravel::now()).to_string().into(),
        );
        context
    }

    fn post_view(&self, post: &Post, with_content: bool) -> serde_json::Value {
        let path = self.permalink(post);
        let terms = post.terms.try_loaded().unwrap_or_default();
        let by_taxonomy = |taxonomy| -> Vec<serde_json::Value> {
            terms
                .iter()
                .filter(|term| term.taxonomy == taxonomy)
                .map(|term| self.term_view(term))
                .collect()
        };
        let meta = post.meta.clone().unwrap_or_default();

        json!({
            "id": post.id,
            "kind": post.kind,
            "title": post.title,
            "slug": post.slug,
            "path": path,
            "url": self.url(&path),
            "excerpt": excerpt(post),
            "content_html": if with_content { markdown::to_html(&post.content, &self.settings.base_url) } else { String::new() },
            "status": post.status,
            "is_draft": post.status == PostStatus::Draft,
            "published_at": permalinks::date_of(post).to_string(),
            "updated_at": post.updated_at.to_string(),
            "template": post.template,
            "parent_id": post.parent_id,
            "menu_order": post.menu_order,
            "categories": by_taxonomy(Taxonomy::Category),
            "tags": by_taxonomy(Taxonomy::Tag),
            "featured_image": post.featured_media_id.and_then(|id| self.media.get(&id)).map(|item| self.media_view(item)),
            "meta": meta.custom,
        })
    }

    fn seo_for(&self, post: &Post, view: &serde_json::Value) -> serde_json::Value {
        let meta = post.meta.clone().unwrap_or_default();
        let is_front = post.kind == PostKind::Page && self.settings.front_page_id == Some(post.id);
        let title = meta.seo_title.unwrap_or_else(|| match is_front {
            true => self.settings.title.clone(),
            false => format!("{} – {}", post.title, self.settings.title),
        });
        let og_image = meta
            .og_image
            .map(|image| self.url(&image))
            .or_else(|| view["featured_image"]["url"].as_str().map(str::to_owned));

        json!({
            "title": title,
            "description": meta.seo_description.unwrap_or_else(|| excerpt(post)),
            "canonical": meta.canonical_url.unwrap_or_else(|| view["url"].as_str().unwrap_or_default().to_owned()),
            "og_image": og_image,
            "og_type": if post.kind == PostKind::Post { "article" } else { "website" },
            "noindex": meta.noindex,
        })
    }

    fn term_view(&self, term: &Term) -> serde_json::Value {
        let path = permalinks::term(term);
        json!({
            "id": term.id,
            "taxonomy": term.taxonomy,
            "name": term.name,
            "slug": term.slug,
            "description": term.description,
            "parent_id": term.parent_id,
            "path": path,
            "url": self.url(&path),
            "count": self.posts_in(term).count(),
        })
    }

    fn taxonomy_view(&self, taxonomy: Taxonomy) -> serde_json::Value {
        self.terms
            .iter()
            .filter(|term| term.taxonomy == taxonomy && self.posts_in(term).next().is_some())
            .map(|term| self.term_view(term))
            .collect()
    }

    fn menu_view(&self, items: &[MenuItem]) -> serde_json::Value {
        items
            .iter()
            .map(|item| {
                json!({
                    "label": item.label,
                    "url": item.url,
                    "href": self.url(&item.url),
                    "children": self.menu_view(&item.children),
                })
            })
            .collect()
    }

    fn media_view(&self, item: &MediaItem) -> serde_json::Value {
        let conversions: Map<String, serde_json::Value> = item
            .conversions
            .iter()
            .map(|(name, url)| (name.clone(), self.url(url).into()))
            .collect();
        json!({
            "id": item.id,
            "url": self.url(&item.url),
            "alt": item.alt.clone().unwrap_or_default(),
            "mime_type": item.mime_type,
            "conversions": conversions,
        })
    }

    fn children_of(&self, page: &Post) -> Vec<serde_json::Value> {
        let mut children: Vec<&Post> = self
            .published_pages()
            .filter(|child| child.parent_id == Some(page.id))
            .collect();
        children.sort_by(|a, b| a.menu_order.cmp(&b.menu_order).then(a.title.cmp(&b.title)));
        children.into_iter().map(|child| self.post_view(child, false)).collect()
    }

    fn published_pages(&self) -> impl Iterator<Item = &Post> {
        self.pages.values().filter(|page| page.is_published())
    }

    fn published_page(&self, id: i64) -> Option<&Post> {
        self.pages.get(&id).filter(|page| page.is_published())
    }

    fn posts_in<'a>(&'a self, term: &'a Term) -> impl Iterator<Item = &'a Post> {
        self.posts.iter().filter(move |post| {
            post.terms
                .try_loaded()
                .is_some_and(|terms| terms.iter().any(|t| t.id == term.id))
        })
    }

    fn url(&self, path: &str) -> String {
        absolute_url(&self.settings.base_url, path)
    }

    fn feed(&self) -> String {
        let mut items = String::new();
        for post in self.posts.iter().take(FEED_SIZE) {
            let url = self.url(&self.permalink(post));
            let categories: String = post
                .terms
                .try_loaded()
                .unwrap_or_default()
                .iter()
                .map(|term| format!("      <category>{}</category>\n", xml(&term.name)))
                .collect();
            items.push_str(&format!(
                "    <item>\n      <title>{}</title>\n      <link>{}</link>\n      <guid isPermaLink=\"true\">{}</guid>\n      <pubDate>{}</pubDate>\n      <description>{}</description>\n{}      <content:encoded><![CDATA[{}]]></content:encoded>\n    </item>\n",
                xml(&post.title),
                xml(&url),
                xml(&url),
                rfc2822(permalinks::date_of(post)),
                xml(&excerpt(post)),
                categories,
                markdown::to_html(&post.content, &self.settings.base_url).replace("]]>", "]]]]><![CDATA[>"),
            ));
        }
        let built = self
            .posts
            .first()
            .map(permalinks::date_of)
            .unwrap_or_else(|| laravel::now().into());

        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\n  <channel>\n    <title>{}</title>\n    <link>{}</link>\n    <description>{}</description>\n    <language>{}</language>\n    <lastBuildDate>{}</lastBuildDate>\n    <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\"/>\n{}  </channel>\n</rss>\n",
            xml(&self.settings.title),
            xml(&self.url("/")),
            xml(&self.settings.tagline),
            xml(&self.settings.language),
            rfc2822(built),
            xml(&self.url("/feed.xml")),
            items,
        )
    }

    fn sitemap<'a>(&self, paths: impl Iterator<Item = &'a String>) -> String {
        let modified: HashMap<String, String> = self
            .posts
            .iter()
            .chain(self.published_pages())
            .map(|post| (self.permalink(post), post.updated_at.strftime("%Y-%m-%d").to_string()))
            .collect();
        let hidden: Vec<String> = self
            .posts
            .iter()
            .chain(self.published_pages())
            .filter(|post| post.meta.as_ref().is_some_and(|meta| meta.noindex))
            .map(|post| self.permalink(post))
            .collect();

        let mut urls = String::new();
        for path in paths.filter(|path| !hidden.contains(path)) {
            urls.push_str(&format!("  <url>\n    <loc>{}</loc>\n", xml(&self.url(path))));
            if let Some(date) = modified.get(path) {
                urls.push_str(&format!("    <lastmod>{date}</lastmod>\n"));
            }
            urls.push_str("  </url>\n");
        }
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n"
        )
    }

    fn robots(&self) -> String {
        format!("User-agent: *\nAllow: /\n\nSitemap: {}\n", self.url("/sitemap.xml"))
    }
}

fn pagination(
    base: &str,
    current: usize,
    total: usize,
    per_page: usize,
    total_items: usize,
    site: &Site,
) -> serde_json::Value {
    let url = |number: usize| site.url(&permalinks::paged(base, number));
    let pages: Vec<serde_json::Value> = (1..=total)
        .map(|number| json!({ "number": number, "url": url(number), "is_current": number == current }))
        .collect();
    json!({
        "current": current,
        "total": total,
        "per_page": per_page,
        "total_items": total_items,
        "prev_url": (current > 1).then(|| url(current - 1)),
        "next_url": (current < total).then(|| url(current + 1)),
        "pages": pages,
    })
}

fn excerpt(post: &Post) -> String {
    match post.excerpt.as_deref().map(str::trim) {
        Some(excerpt) if !excerpt.is_empty() => excerpt.to_owned(),
        _ => markdown::truncate(&markdown::to_text(&post.content), EXCERPT_LENGTH),
    }
}

fn rfc2822(timestamp: Timestamp) -> String {
    timestamp.strftime("%a, %d %b %Y %H:%M:%S +0000").to_string()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
