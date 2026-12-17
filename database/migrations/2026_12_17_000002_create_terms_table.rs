use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("terms", |table| {
            table.id();
            table.enumeration("taxonomy", ["category", "tag"]);
            table.string("name");
            table.string("slug").nullable();
            table.text("description").nullable();
            table.foreign_id("parent_id").nullable().references("terms").null_on_delete();
            table.timestamps();

            table.unique(["taxonomy", "slug"]);
        })
        .await?;

    tx.schema()
        .create("post_term", |table| {
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("term_id").constrained().cascade_on_delete();

            table.unique(["post_id", "term_id"]);
        })
        .await
}
