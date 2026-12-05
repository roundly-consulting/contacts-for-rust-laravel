use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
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
