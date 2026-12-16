//! The contacts that share one primary: one owner (or none), one raw kind, live rows only (the
//! PHP twin's `KindGroup`). A custom kind (`whatsapp`) is its own group, not part of `custom`.

use laravel::db::Builder;

use crate::error::{ContactsError, Result};
use crate::models::Contact;

/// The live group of `member`, of `kind` when given (else the member's own).
pub(crate) fn of(member: &Contact, kind: Option<&str>) -> Builder<Contact> {
    let kind = kind.unwrap_or_else(|| member.kind_key()).to_owned();
    let query = Contact::not_trashed().filter(Contact::kind.eq(kind));
    let query = match &member.owner_type {
        Some(owner_type) => query.filter(Contact::owner_type.eq(owner_type.as_str())),
        None => query.filter(Contact::owner_type.is_null()),
    };
    match member.owner_id {
        Some(owner_id) => query.filter(Contact::owner_id.eq(owner_id)),
        None => query.filter(Contact::owner_id.is_null()),
    }
}

/// Locks the live group in key order, so concurrent promotions queue up instead of deadlocking.
pub(crate) async fn lock(stored: &Contact) -> Result<Vec<Contact>> {
    Ok(of(stored, None).order_by(Contact::id).lock_for_update().get().await?)
}

/// The stored row read again, trashed or not.
pub(crate) async fn read(id: i64, locked: bool) -> Result<Option<Contact>> {
    let query = Contact::query().filter(Contact::id.eq(id));
    let query = if locked { query.lock_for_update() } else { query };
    Ok(query.first().await?)
}

/// The stored row read again, trashed or not; [`ContactsError::NotFound`] when it is gone.
pub(crate) async fn stored(id: i64, locked: bool) -> Result<Contact> {
    read(id, locked).await?.ok_or(ContactsError::NotFound(id))
}

/// Locks the group of a row read without a lock and returns the row as it stands. A write
/// committed in between can move the row to another group (a new kind) or trash it; then it is
/// read again under its own lock, and the group it is in now (if live) is locked instead.
pub(crate) async fn lock_with(mut stored: Contact) -> Result<Contact> {
    let group = lock(&stored).await?;
    if let Some(row) = group.iter().find(|row| row.id == stored.id) {
        stored.is_primary = row.is_primary;
        return Ok(stored);
    }
    let current = self::stored(stored.id, true).await?;
    if !current.is_trashed() {
        lock(&current).await?;
    }
    Ok(current)
}

/// Whether another live contact of the group holds the primary.
pub(crate) async fn has_other_primary(member: &Contact, kind: Option<&str>) -> Result<bool> {
    Ok(of(member, kind)
        .filter(Contact::id.ne(member.id))
        .filter(Contact::is_primary.eq(true))
        .exists()
        .await?)
}

/// Runs `work` in a transaction (a savepoint when one is open), three attempts on a deadlock.
pub(crate) async fn transaction<T, F>(work: F) -> Result<T>
where
    F: AsyncFnOnce() -> Result<T> + Clone,
{
    // Boxed once here: 0.3's transaction future is past clippy's `large_futures` limit.
    Box::pin(laravel::db::transaction_with_attempts(3, async move |_tx| {
        work().await.map_err(ContactsError::into_framework)
    }))
    .await
    .map_err(ContactsError::lift)
}
