use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menus", |table| {
            table.id();
            table.string("location").unique();
            table.string("name");
            table.json("items");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("settings", |table| {
            table.id();
            table.string("key").unique();
            table.json("value");
            table.timestamps();
        })
        .await
}
