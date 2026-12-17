use app::jobs::BuildSite;
use app::models::{Build, BuildStatus, Menu, MenuItem, Post, PostKind, PostStatus, SiteSettings, Taxonomy, Term};
use app::publishing::{self, BUILD_DISK, DEPLOY_DISK, MANIFEST};
use laravel::model::create;
use laravel::queue;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(time: &str) -> Timestamp {
    time.parse().unwrap()
}

async fn post(title: &str, status: PostStatus, published_at: &str) -> laravel::Result<Post> {
    create!(Post {
        title,
        content: format!("# {title}\n\nBody of **{title}**."),
        status,
        published_at: at(published_at)
    })
    .await
}

async fn page(title: &str, parent: Option<&Post>) -> laravel::Result<Post> {
    create!(Post {
        kind: PostKind::Page,
        title,
        content: format!("About {title}."),
        status: PostStatus::Published,
        published_at: at("2026-01-01T00:00:00Z"),
        parent_id: parent.map(|parent| parent.id)
    })
    .await
}

/// A small site: two published posts in a category and tag, a draft, a scheduled post and two pages.
async fn seed_site() -> laravel::Result<()> {
    SiteSettings::put("title", "Test Site".into()).await?;
    SiteSettings::put("base_url", "https://example.com".into()).await?;

    let news = create!(Term {
        taxonomy: Taxonomy::Category,
        name: "News"
    })
    .await?;
    let rust = create!(Term {
        taxonomy: Taxonomy::Tag,
        name: "Rust"
    })
    .await?;

    let hello = post("Hello World", PostStatus::Published, "2026-03-05T10:00:00Z").await?;
    hello.terms().attach(&[news.id, rust.id]).await?;
    let second = post("Second Post", PostStatus::Published, "2026-04-10T10:00:00Z").await?;
    second.terms().attach(&[news.id]).await?;
    post("Secret Draft", PostStatus::Draft, "2026-03-01T10:00:00Z").await?;
    post("Future Post", PostStatus::Published, "2099-01-01T10:00:00Z").await?;

    let about = page("About", None).await?;
    page("Team", Some(&about)).await?;

    let items = vec![MenuItem {
        label: "About".into(),
        url: "/about/".into(),
        children: vec![],
    }];
    create!(Menu {
        location: "primary",
        name: "Primary",
        items
    })
    .await?;
    Ok(())
}

async fn contents(disk: &FakeDisk, path: &str) -> String {
    String::from_utf8(disk.get(path).await.unwrap().to_vec()).unwrap()
}

#[laravel::test]
async fn permalinks_follow_the_configured_patterns(_app: Application) -> laravel::Result<()> {
    let hello = post("Hello World", PostStatus::Published, "2026-03-05T10:00:00Z").await?;
    assert_eq!(publishing::permalink(&hello).await?, "/2026/03/hello-world/");

    SiteSettings::put("post_permalink", "/blog/{year}/{month}/{day}/{slug}/".into()).await?;
    assert_eq!(publishing::permalink(&hello).await?, "/blog/2026/03/05/hello-world/");

    SiteSettings::put("post_permalink", "/{slug}.html".into()).await?;
    assert_eq!(publishing::permalink(&hello).await?, "/hello-world.html");

    let about = page("About", None).await?;
    let team = page("Team", Some(&about)).await?;
    let people = page("People", Some(&team)).await?;
    assert_eq!(publishing::permalink(&about).await?, "/about/");
    assert_eq!(publishing::permalink(&people).await?, "/about/team/people/");

    SiteSettings::put("base_url", "https://example.com/".into()).await?;
    assert_eq!(publishing::url(&team).await?, "https://example.com/about/team/");

    SiteSettings::put("front_page_id", about.id.into()).await?;
    assert_eq!(publishing::permalink(&about).await?, "/");
    Ok(())
}

#[laravel::test]
async fn building_renders_the_published_site(_app: Application) -> laravel::Result<()> {
    let output = storage::fake(BUILD_DISK)?;
    seed_site().await?;

    let build = publishing::build(false).await?;

    assert_eq!(build.status, BuildStatus::Succeeded, "{:?}", build.log);
    assert!(build.pages_rendered >= 7);
    assert!(build.started_at.is_some() && build.finished_at.is_some());
    for path in [
        "index.html",
        "2026/03/hello-world/index.html",
        "2026/04/second-post/index.html",
        "about/index.html",
        "about/team/index.html",
        "category/news/index.html",
        "tag/rust/index.html",
        "404.html",
        "feed.xml",
        "sitemap.xml",
        "robots.txt",
        "assets/style.css",
    ] {
        output.assert_exists(path).await;
    }
    output.assert_missing("2026/03/secret-draft/index.html").await;
    output.assert_missing("2099/01/future-post/index.html").await;

    let index = contents(&output, "index.html").await;
    assert!(index.contains("Second Post") && index.contains("Hello World"));
    assert!(!index.contains("Secret Draft") && !index.contains("Future Post"));
    assert!(
        index.contains(r#"href="https://example.com/about/""#),
        "menu links are absolute"
    );

    let single = contents(&output, "2026/03/hello-world/index.html").await;
    assert!(single.contains("<strong>Hello World</strong>"));
    assert!(single.contains(r#"<link rel="canonical" href="https://example.com/2026/03/hello-world/">"#));
    assert!(single.contains(r#"href="https://example.com/tag/rust/""#));

    let feed = contents(&output, "feed.xml").await;
    assert!(feed.contains("<rss version=\"2.0\"") && feed.contains("https://example.com/2026/03/hello-world/"));
    assert!(!feed.contains("Secret Draft"));
    let sitemap = contents(&output, "sitemap.xml").await;
    assert!(sitemap.contains("<loc>https://example.com/about/team/</loc>"));
    assert!(!sitemap.contains("404"));
    assert!(
        contents(&output, "robots.txt")
            .await
            .contains("Sitemap: https://example.com/sitemap.xml")
    );
    Ok(())
}

#[laravel::test]
async fn listings_are_paginated_and_stale_output_is_removed(_app: Application) -> laravel::Result<()> {
    let output = storage::fake(BUILD_DISK)?;
    SiteSettings::put("posts_per_page", 2.into()).await?;
    for day in 1..=5 {
        post(
            &format!("Post {day}"),
            PostStatus::Published,
            &format!("2026-05-0{day}T10:00:00Z"),
        )
        .await?;
    }
    output.put("stale/index.html", "old").await?;

    publishing::build(false).await?;

    output.assert_exists("page/2/index.html").await;
    output.assert_exists("page/3/index.html").await;
    output.assert_missing("page/4/index.html").await;
    output.assert_missing("stale/index.html").await;
    let first = contents(&output, "index.html").await;
    assert!(first.contains("Post 5") && first.contains("Post 4") && !first.contains("Post 3"));
    assert!(first.contains(r#"href="http://localhost:8000/page/2/""#));
    Ok(())
}

#[laravel::test]
async fn a_static_front_page_moves_the_post_index_to_blog(_app: Application) -> laravel::Result<()> {
    let output = storage::fake(BUILD_DISK)?;
    let home = page("Welcome Home", None).await?;
    post("Hello World", PostStatus::Published, "2026-03-05T10:00:00Z").await?;
    SiteSettings::put("front_page_id", home.id.into()).await?;

    publishing::build(false).await?;

    assert!(contents(&output, "index.html").await.contains("About Welcome Home."));
    assert!(contents(&output, "blog/index.html").await.contains("Hello World"));
    output.assert_missing("welcome-home/index.html").await;
    Ok(())
}

#[laravel::test]
async fn deploys_are_incremental(_app: Application) -> laravel::Result<()> {
    storage::fake(BUILD_DISK)?;
    let site = storage::fake(DEPLOY_DISK)?;
    seed_site().await?;

    let first = publishing::build(true).await?;
    assert_eq!(first.status, BuildStatus::Succeeded, "{:?}", first.log);
    assert!(first.files_uploaded > 10);
    site.assert_exists("2026/03/hello-world/index.html").await;
    site.assert_exists(MANIFEST).await;

    let second = publishing::build(true).await?;
    assert_eq!(second.files_uploaded, 0);

    let hello = Post::query()
        .filter(Post::title.eq("Hello World"))
        .first()
        .await?
        .unwrap();
    hello.delete().await?;
    let third = publishing::build(true).await?;

    site.assert_missing("2026/03/hello-world/index.html").await;
    site.assert_missing("tag/rust/index.html").await;
    assert!(third.files_uploaded > 0 && third.files_uploaded < first.files_uploaded);
    Ok(())
}

#[laravel::test]
async fn previews_render_drafts_with_the_theme(_app: Application) -> laravel::Result<()> {
    let draft = post("Secret Draft", PostStatus::Draft, "2026-03-01T10:00:00Z").await?;

    let html = publishing::preview(&draft).await?;

    assert!(html.contains("<h1>Secret Draft</h1>"));
    assert!(html.contains("<strong>Secret Draft</strong>"));
    Ok(())
}

#[laravel::test]
async fn alternate_templates_are_used_when_the_theme_has_them(_app: Application) -> laravel::Result<()> {
    let mut wide = page("Wide", None).await?;
    laravel::model::update!(wide { template: "wide" }).await?;
    let mut missing = page("Missing", None).await?;
    laravel::model::update!(missing { template: "nope" }).await?;

    assert!(publishing::preview(&wide).await?.contains("max-width: 72rem"));
    assert!(!publishing::preview(&missing).await?.contains("max-width: 72rem"));
    Ok(())
}

#[laravel::test]
async fn dispatching_a_build_queues_one_job(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();

    let build = publishing::dispatch_build(true).await?;
    let again = publishing::dispatch_build(true).await?;

    assert_eq!(build.status, BuildStatus::Pending);
    assert_eq!(again.id, build.id);
    queue.assert_pushed_times::<BuildSite>(1);
    Ok(())
}

#[laravel::test]
async fn the_build_job_runs_the_pending_build(app: Application) -> laravel::Result<()> {
    storage::fake(BUILD_DISK)?;
    let build = create!(Build { deploy: false }).await?;

    app.job(BuildSite { build: build.clone() }).await.assert_succeeded();

    let build = Build::find_or_fail(build.id).await?;
    assert_eq!(build.status, BuildStatus::Succeeded);
    assert!(build.log.unwrap_or_default().contains("Rendered"));
    Ok(())
}

#[laravel::test]
async fn the_build_command_prints_a_summary(app: Application) -> laravel::Result<()> {
    storage::fake(BUILD_DISK)?;
    storage::fake(DEPLOY_DISK)?;
    seed_site().await?;

    app.command("site:build --deploy")
        .await
        .assert_successful()
        .assert_error_output_contains("uploaded");
    Ok(())
}

#[laravel::test]
async fn the_built_site_can_be_browsed_locally(app: Application) -> laravel::Result<()> {
    storage::fake(BUILD_DISK)?;
    seed_site().await?;
    publishing::build(false).await?;

    app.get("/_site")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/html")
        .assert_see("Hello World")
        .assert_see_html(r#"href="/_site/2026/03/hello-world/""#);
    app.get("/_site/about/team/")
        .await
        .assert_ok()
        .assert_see("About Team.");
    app.get("/_site/assets/style.css")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/css");
    app.get("/_site/missing/")
        .await
        .assert_status(404)
        .assert_see("Page not found");
    Ok(())
}
