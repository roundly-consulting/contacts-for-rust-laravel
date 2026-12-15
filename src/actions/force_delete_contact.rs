use super::{group, support};
use crate::error::Result;
use crate::models::Contact;

/// Deletes a contact for good, trashed or not, with every structured address and relationship
/// edge it has (PHP's `$contact->forceDelete()`). The framework's `Deleted<Contact>` model
/// event announces it, not `ContactDeleted` (a soft delete's, as in PHP); no other contact is
/// promoted, as in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct ForceDeleteContact;

impl ForceDeleteContact {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Deletes `contact`.
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotFound`](crate::ContactsError::NotFound) when the row is gone.
    pub async fn execute(&self, contact: &Contact) -> Result<()> {
        let id = contact.id;
        group::transaction(async || {
            // The model's `deleting` hook takes its addresses and relationship edges along.
            group::stored(id, true).await?.delete().await?;
            Ok(())
        })
        .await?;
        support::flush_connection_cache().await
    }
}
