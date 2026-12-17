use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.enumeration("kind", ["post", "page"]).default("post");
            table.string("title");
            table.string("slug").nullable();
            table.text("excerpt").nullable();
            table.long_text("content");
            table.enumeration("status", ["draft", "published"]).default("draft");
            table.timestamp("published_at").nullable();
            table.foreign_id("parent_id").nullable().references("posts").null_on_delete();
            table.integer("menu_order").default(0);
            table.string("template").nullable();
            table.big_integer("featured_media_id").nullable();
            table.json("meta").nullable();
            table.timestamps();

            table.unique(["kind", "slug"]);
            table.index(["kind", "status", "published_at"]);
        })
        .await
}
