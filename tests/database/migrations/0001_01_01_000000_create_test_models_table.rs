use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("test_models", |table| {
            table.id();
            table.json("name").nullable();
            table.json("other_field").nullable();
        })
        .await
}
