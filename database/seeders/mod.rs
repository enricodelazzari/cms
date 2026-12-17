use laravel::db::seeder;
use laravel::model::create;
use laravel::time::Timestamp;

use crate::models::{Menu, MenuItem, Post, PostKind, PostStatus, SiteSettings, Taxonomy, Term, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let admin = create!(User::factory() {
        name: "Admin",
        email: "admin@example.com",
    })
    .await?;

    SiteSettings::put("title", "My Static Site".into()).await?;
    SiteSettings::put("tagline", "Built with Laravel for Rust".into()).await?;

    let news = create!(Term {
        taxonomy: Taxonomy::Category,
        name: "News"
    })
    .await?;

    let published_at: Timestamp = laravel::now().into();
    let hello = create!(Post {
        user: &admin,
        kind: PostKind::Post,
        title: "Hello world",
        excerpt: "Welcome to your new static site.",
        content: "Welcome! This is your first post. Ask Claude to write the next one.",
        status: PostStatus::Published,
        published_at,
    })
    .await?;
    hello.terms().attach(&[news.id]).await?;

    create!(Post {
        user: &admin,
        kind: PostKind::Page,
        title: "About",
        content: "This site is generated as static HTML and served from S3.",
        status: PostStatus::Published,
        published_at,
    })
    .await?;

    let items = vec![
        MenuItem {
            label: "Home".into(),
            url: "/".into(),
            children: vec![],
        },
        MenuItem {
            label: "About".into(),
            url: "/about/".into(),
            children: vec![],
        },
    ];
    create!(Menu {
        location: "primary",
        name: "Primary",
        items
    })
    .await?;

    Ok(())
}
