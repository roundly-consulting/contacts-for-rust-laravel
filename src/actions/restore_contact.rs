use laravel::event;
use laravel::model::update;

use super::{group, support};
use crate::error::Result;
use crate::events::ContactRestored;
use crate::models::Contact;

/// Restores a trashed contact with the addresses and relationship edges trashed with it (PHP's
/// `$contact->restore()`). A deleted primary keeps its flag, so the restore gives it back while
/// its kind has no other primary; when one holds the slot by now, it comes back plain.
/// Dispatches `ContactRestored`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RestoreContact;

impl RestoreContact {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Restores `contact`; `false` when it wasn't trashed (nothing is written).
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotFound`](crate::ContactsError::NotFound) when the row is gone.
    pub async fn execute(&self, contact: &Contact) -> Result<bool> {
        let restored = match Self::attempt(contact.id).await {
            Err(error) if error.is_unique_violation() => Self::attempt(contact.id).await,
            result => result,
        }?;
        let Some(restored) = restored else {
            return Ok(false);
        };
        support::flush_connection_cache().await?;
        event::dispatch(ContactRestored { contact: restored }).await?;
        Ok(true)
    }

    async fn attempt(id: i64) -> Result<Option<Contact>> {
        group::transaction(async || {
            let mut stored = group::stored(id, true).await?;
            let Some(stamp) = stored.deleted_at else {
                return Ok(None);
            };
            let primary = stored.is_primary && {
                group::lock(&stored).await?;
                !group::has_other_primary(&stored, None).await?
            };
            update!(stored {
                deleted_at: None,
                is_primary: primary,
            })
            .await?;
            support::restore_dependents(&stored, stamp).await?;
            Ok(Some(stored))
        })
        .await
    }
}
