use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("builds", |table| {
            table.id();
            table.enumeration("status", ["pending", "running", "succeeded", "failed"]).default("pending");
            table.boolean("deploy").default(false);
            table.integer("pages_rendered").default(0);
            table.integer("files_uploaded").default(0);
            table.long_text("log").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();
        })
        .await
}
