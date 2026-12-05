use laravel::event;

use super::promote_next_primary_contact::PromoteNextPrimaryContact;
use super::{group, support};
use crate::error::Result;
use crate::events::ContactDeleted;
use crate::models::Contact;
use crate::time;

/// Trashes a contact with its structured addresses and relationship edges (PHP
/// `DeleteContactAction` + the model's soft delete). A trashed contact is left alone, so its
/// stamp (by which a restore finds what went down with it) is never overwritten. Dispatches
/// `ContactDeleted`; a deleted primary hands its slot to the next contact of its kind.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeleteContact {
    promote_next: PromoteNextPrimaryContact,
}

impl DeleteContact {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Trashes `contact`.
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotFound`](crate::ContactsError::NotFound) when the row is gone.
    pub async fn execute(&self, contact: &Contact) -> Result<()> {
        if contact.is_trashed() {
            return Ok(());
        }
        let id = contact.id;
        let trashed = group::transaction(async || {
            let stored = group::stored(id, true).await?;
            if stored.is_trashed() {
                return Ok(None);
            }
            let stamp = time::now();
            Contact::query()
                .filter(Contact::id.eq(id))
                .update()
                .deleted_at(Some(stamp))
                .await?;
            support::trash_dependents(&stored, stamp).await?;
            Ok(Some(group::stored(id, false).await?))
        })
        .await?;
        let Some(trashed) = trashed else {
            return Ok(());
        };
        support::flush_connection_cache().await?;
        event::dispatch(ContactDeleted {
            contact: trashed.clone(),
        })
        .await?;
        if trashed.is_primary {
            let kind = trashed.kind_key().to_owned();
            self.promote_next.execute(&trashed, &kind).await?;
        }
        Ok(())
    }
}
