use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("companies", |table| {
            table.id();
            table.string("name").default("company");
        })
        .await?;
    tx.schema()
        .create("people", |table| {
            table.id();
            table.string("name").default("person");
        })
        .await
}
