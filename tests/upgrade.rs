//! The second migration on a table that already holds data (a host that ran the first one
//! before): duplicate live primaries are demoted before the partial unique index goes on, in
//! every owner key build.

mod common;

use contacts_for_rust_laravel::keys::OwnerKey;
use contacts_for_rust_laravel::{Contact, ContactData, ModelRef, contacts};
use laravel::db::{self, Driver};
use laravel::testing::prelude::*;

#[path = "../database/migrations/0002_update_contacts_table_with_one_primary_per_kind.rs"]
mod one_primary_per_kind;

#[cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]
fn new_key() -> OwnerKey {
    7
}

#[cfg(feature = "uuid-keys")]
fn new_key() -> OwnerKey {
    laravel::str::uuid7()
}

#[cfg(feature = "ulid-keys")]
fn new_key() -> OwnerKey {
    OwnerKey::generate()
}

#[laravel::test(app = common::create)]
async fn the_upgrade_demotes_duplicate_primaries_of_any_key_type(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = ModelRef::new("company", new_key());
    let api = contacts().await?;
    let first = api.add(&acme, ContactData::email("a@acme.test")).await?;
    let second = api.add(&acme, ContactData::email("b@acme.test")).await?;
    let phone = api.add(&acme, ContactData::phone("+421900000000")).await?;

    // Rows from before the index: two live primaries in one group.
    let connection = db::default_connection()?;
    if matches!(connection.driver(), Driver::Postgres | Driver::Sqlite) {
        connection
            .query("drop index \"contacts_one_primary_per_kind\"")
            .statement()
            .await?;
    }
    Contact::query()
        .filter(Contact::id.eq(second.id))
        .update()
        .is_primary(true)
        .await?;

    let mut tx = db::begin().await?;
    one_primary_per_kind::migrate(&mut tx).await?;
    tx.commit().await?;

    let primaries = Contact::not_trashed()
        .filter(Contact::is_primary.eq(true))
        .order_by(Contact::id)
        .pluck(Contact::id)
        .await?;
    assert_eq!(
        primaries,
        vec![first.id, phone.id],
        "the first by position keeps the flag"
    );
    Ok(())
}
