use app::models::{ApiToken, Post, PostKind, PostStatus, SiteSettings, Taxonomy, Term, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_redirects_to_the_admin(app: Application) {
    app.get("/").await.assert_redirect_to("/admin");
}

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/admin").await.assert_redirect_to("/admin/login");
    app.get("/admin/posts").await.assert_redirect_to("/admin/login");
    app.get("/admin/login").await.assert_inertia().component("Admin/Login");
}

#[laravel::test]
async fn users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    let response = app
        .post("/admin/login")
        .json(json!({ "email": user.email, "password": "password", "remember": "1" }))
        .await;
    response.assert_redirect_to("/admin").assert_authenticated_as(&user);

    app.get("/admin")
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .component("Admin/Dashboard")
        .equals("counts.posts.published", 0)
        .equals("auth.user.email", user.email.as_str());

    app.post("/admin/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/login");
    Ok(())
}

#[laravel::test]
async fn wrong_passwords_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn posts_index_filters_by_status_and_search(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Post {
        title: "Rust on S3",
        content: "",
        status: PostStatus::Published
    })
    .await?;
    create!(Post {
        title: "Draft idea",
        content: ""
    })
    .await?;
    create!(Post {
        kind: PostKind::Page,
        title: "About",
        content: ""
    })
    .await?;

    app.get("/admin/posts")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Content/Index")
        .equals("kind", "post")
        .has_count("posts.data", 2);

    app.get("/admin/posts?status=draft&search=idea")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("posts.data", 1)
        .equals("posts.data.0.title", "Draft idea");

    app.get("/admin/pages")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("posts.data", 1);
    Ok(())
}

#[laravel::test]
async fn posts_can_be_created_with_terms_and_seo(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let news = create!(Term {
        taxonomy: Taxonomy::Category,
        name: "News"
    })
    .await?;

    app.post("/admin/posts")
        .acting_as(&user)
        .json(json!({
            "title": "Hello from the admin",
            "slug": null,
            "excerpt": "Short",
            "content": "# Hi",
            "status": "published",
            "published_at": null,
            "parent_id": null,
            "menu_order": 0,
            "template": null,
            "featured_media_id": null,
            "term_ids": [news.id],
            "new_tags": ["Rust", " "],
            "meta": { "seo_title": "SEO", "seo_description": null, "og_image": null, "canonical_url": null, "noindex": true },
        }))
        .await
        .assert_redirect();

    let post = Post::query()
        .with(Post::terms)
        .filter(Post::title.eq("Hello from the admin"))
        .first()
        .await?
        .expect("post was created");
    assert_eq!(post.slug.as_deref(), Some("hello-from-the-admin"));
    assert_eq!(post.user_id, Some(user.id));
    assert!(post.is_published());
    assert_eq!(
        post.meta.as_ref().and_then(|meta| meta.seo_title.as_deref()),
        Some("SEO")
    );
    let mut names: Vec<_> = post.terms.iter().map(|term| term.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["News", "Rust"]);

    app.get(format!("/admin/posts/{}/edit", post.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Content/Edit")
        .equals("post.title", "Hello from the admin")
        .has_count("term_ids", 2)
        .has("permalink");
    Ok(())
}

#[laravel::test]
async fn posts_can_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let post = create!(Post {
        title: "Bye",
        content: ""
    })
    .await?;

    app.delete(format!("/admin/posts/{}", post.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/posts");
    assert!(Post::find(post.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn pages_are_not_editable_through_posts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Post {
        kind: PostKind::Page,
        title: "About",
        content: ""
    })
    .await?;

    app.get(format!("/admin/posts/{}/edit", page.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("kind", "page");
    Ok(())
}

#[laravel::test]
async fn settings_can_be_updated(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // Inertia's <Form> submits every field as a string in a JSON body.
    app.put("/admin/settings")
        .acting_as(&user)
        .json(json!({
            "title": "Claude's Blog",
            "tagline": "",
            "base_url": "https://blog.example.com/",
            "language": "it",
            "theme": "default",
            "posts_per_page": "5",
            "front_page_id": "",
            "post_permalink": "/{slug}/",
        }))
        .await
        .assert_redirect_to("/admin/settings/edit");

    let settings = SiteSettings::load().await?;
    assert_eq!(settings.title, "Claude's Blog");
    assert_eq!(settings.base_url, "https://blog.example.com");
    assert_eq!(settings.posts_per_page, 5);
    assert_eq!(settings.post_permalink, "/{slug}/");
    assert_eq!(settings.front_page_id, None);

    app.put("/admin/settings")
        .acting_as(&user)
        .form([
            ("title", "x"),
            ("base_url", "https://blog.example.com"),
            ("language", "it"),
            ("theme", "default"),
            ("posts_per_page", "5"),
            ("post_permalink", "/{year}/"),
        ])
        .await
        .assert_invalid(&["post_permalink"]);
    Ok(())
}

#[laravel::test]
async fn api_tokens_are_shown_once_and_can_be_revoked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post("/admin/api-tokens")
        .acting_as(&user)
        .form([("name", "Claude Code")])
        .await;
    response.assert_redirect_to("/admin/api-tokens");

    let token = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .first()
        .await?
        .expect("token was created");
    assert_eq!(token.name, "Claude Code");

    app.get("/admin/api-tokens")
        .with_cookies_from(&response)
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/ApiTokens/Index")
        .has_count("tokens", 1)
        .missing("tokens.0.token_hash")
        .has_flash("token.plain");

    let other = User::factory().create().await?;
    app.delete(format!("/admin/api-tokens/{}", token.id))
        .acting_as(&other)
        .await
        .assert_not_found();
    app.delete(format!("/admin/api-tokens/{}", token.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/api-tokens");
    assert!(ApiToken::find(token.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn menus_store_nested_items(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/menus")
        .acting_as(&user)
        .json(json!({
            "location": "footer",
            "name": "Footer",
            "items": [{ "label": "Docs", "url": "/docs/", "children": [{ "label": "API", "url": "/docs/api/" }] }],
        }))
        .await
        .assert_redirect();

    let menu = app::models::Menu::query().first().await?.expect("menu was created");
    assert_eq!(menu.items[0].children[0].label, "API");
    Ok(())
}

#[laravel::test]
async fn admin_pages_render_with_stub_modules(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (path, component) in [
        ("/admin/terms", "Admin/Terms/Index"),
        ("/admin/menus", "Admin/Menus/Index"),
        ("/admin/menus/create", "Admin/Menus/Edit"),
        ("/admin/media", "Admin/Media/Index"),
        ("/admin/builds", "Admin/Builds/Index"),
        ("/admin/settings/edit", "Admin/Settings"),
        ("/admin/posts/create", "Admin/Content/Edit"),
    ] {
        app.get(path)
            .acting_as(&user)
            .await
            .assert_inertia()
            .component(component);
    }

    let post = create!(Post {
        title: "Preview me",
        content: "Hello"
    })
    .await?;
    app.get(format!("/admin/posts/{}/preview", post.id))
        .acting_as(&user)
        .await
        .assert_ok();
    Ok(())
}
