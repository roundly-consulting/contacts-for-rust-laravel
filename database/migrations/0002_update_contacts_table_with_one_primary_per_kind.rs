//! At most one live primary per owner + kind, enforced by the engine: the PHP twin's
//! `update_contacts_table_with_one_primary_per_kind.php`.
//!
//! Promotion locks the owner's kind group, which serialises it on MySQL and PostgreSQL. But
//! PostgreSQL's `FOR UPDATE` can't see a primary committed after the lock was taken, so two
//! promotions racing that way would both win: this partial unique index refuses the second, and
//! the promotion retries against the committed winner. SQLite gets the same index. MySQL and
//! MariaDB have no partial indexes and rely on the lock. Trashed rows hold no slot, and owner-less
//! contacts aren't covered (NULL owners never collide in a unique index).
//!
//! Rows written before the index may hold two live primaries in a group, which would make
//! creating it fail, so those are demoted first: the first by position (then id) keeps the flag.

use std::collections::HashSet;

use laravel::db::{self, AnyTransaction, Driver};

/// `owner_id` as the column holds it: an integer, or a UUID / ULID as its stored text (grouped
/// by that spelling, as the unique index compares it).
#[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
type StoredKey = i64;
#[cfg(any(feature = "ulid-keys", feature = "uuid-keys"))]
type StoredKey = String;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let rows = db::query!(
        tx,
        "select id, owner_type, owner_id, type from contacts where is_primary and deleted_at is null order by position, id"
    )
    .select()
    .await?;

    let mut kept = HashSet::new();
    let mut demoted = Vec::new();
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let owner_type: Option<String> = row.try_get("owner_type")?;
        let owner_id: Option<StoredKey> = row.try_get("owner_id")?;
        let kind: String = row.try_get("type")?;
        if !kept.insert((owner_type, owner_id, kind)) {
            demoted.push(id);
        }
    }
    let plain = false;
    for id in demoted {
        db::query!(tx, "update contacts set is_primary = {plain} where id = {id}")
            .update()
            .await?;
    }

    match tx.driver() {
        Driver::Postgres | Driver::Sqlite => {
            tx.query(
                "create unique index \"contacts_one_primary_per_kind\" on \"contacts\" \
                 (\"owner_type\", \"owner_id\", \"type\") where \"is_primary\" and \"deleted_at\" is null",
            )
            .statement()
            .await?;
        }
        Driver::MySql | Driver::MariaDb => {}
    }

    Ok(())
}
