//! The `contacts` table, column for column the PHP twin's `create_contacts_table.php`: integer
//! owner keys, or UUID / ULID ones with the `uuid-keys` / `ulid-keys` feature (`contacts.key_type`).

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contacts", |table| {
            table.id();
            #[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
            table.nullable_morphs("owner");
            #[cfg(feature = "uuid-keys")]
            table.nullable_uuid_morphs("owner");
            #[cfg(feature = "ulid-keys")]
            table.nullable_ulid_morphs("owner");
            table.string("type").default("custom").index();
            table.string("name");
            table.string("value").nullable();
            table.string("label").nullable();
            table.string("category").nullable().index();
            // Quoted, as the PHP twin writes them: the schema golden compares the DDL default.
            table.boolean("is_primary").default("0");
            table.integer("position").unsigned().default("0");
            table.timestamp("verified_at").nullable();
            table.string("verification_token").nullable();
            table.timestamp("verification_expires_at").nullable();
            table.small_integer("verification_attempts").unsigned().default("0");
            table.jsonb("meta").nullable();
            table.timestamps();
            table.soft_deletes();

            table
                .index(["owner_type", "owner_id", "type"])
                .name("contacts_owner_type_idx");
            table
                .index(["owner_type", "owner_id", "type", "is_primary"])
                .name("contacts_owner_type_primary_idx");
        })
        .await
}
