use app::models::{Post, PostKind, Taxonomy, Term};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn slugs_are_generated_and_scoped_by_kind(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: "Hello World",
        content: ""
    })
    .await?;
    let page = create!(Post {
        kind: PostKind::Page,
        title: "Hello World",
        content: ""
    })
    .await?;
    let again = create!(Post {
        title: "Hello World",
        content: ""
    })
    .await?;

    assert_eq!(post.slug.as_deref(), Some("hello-world"));
    assert_eq!(page.slug.as_deref(), Some("hello-world"));
    assert_eq!(again.slug.as_deref(), Some("hello-world-1"));
    Ok(())
}

#[laravel::test]
async fn terms_attach_to_posts(_app: Application) -> laravel::Result<()> {
    let tag = create!(Term {
        taxonomy: Taxonomy::Tag,
        name: "Rust Lang"
    })
    .await?;
    let post = create!(Post {
        title: "Tagged",
        content: ""
    })
    .await?;
    post.terms().attach(&[tag.id]).await?;

    let loaded = Post::query().with(Post::terms).find_or_fail(post.id).await?;
    assert_eq!(loaded.terms.len(), 1);
    assert_eq!(tag.slug.as_deref(), Some("rust-lang"));
    Ok(())
}
