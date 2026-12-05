use laravel::event;

use super::group;
use crate::config::ContactsConfig;
use crate::error::{ContactsError, Result};
use crate::events::PrimaryContactChanged;
use crate::models::Contact;

/// Makes a contact its owner's primary contact of its kind, demoting the one that held the slot
/// (PHP `SetPrimaryContactAction`).
///
/// The kind group is locked first, so concurrent promotions queue up. On PostgreSQL a primary
/// committed after the lock was taken is invisible to it; the one-primary index refuses the
/// second promotion, and it runs once more against the committed winner. Dispatches
/// `PrimaryContactChanged` with the contact as stored and the demoted one.
#[derive(Debug, Clone, Copy, Default)]
pub struct SetPrimaryContact;

impl SetPrimaryContact {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Promotes `contact` and returns it as stored.
    ///
    /// # Errors
    ///
    /// [`ContactsError::PrimaryTrashed`] for a deleted contact,
    /// [`ContactsError::PrimaryRequiresOwner`] for an owner-less one while
    /// `CONTACTS_REQUIRE_OWNER_FOR_PRIMARY` is on, [`ContactsError::NotFound`] when the row is
    /// gone.
    pub async fn execute(&self, contact: &Contact) -> Result<Contact> {
        if contact.is_trashed() {
            return Err(ContactsError::PrimaryTrashed);
        }
        if contact.owner_id.is_none() && ContactsConfig::current().require_owner_for_primary {
            return Err(ContactsError::PrimaryRequiresOwner);
        }
        let previous = match Self::attempt(contact.id).await {
            Err(error) if error.is_unique_violation() => Self::attempt(contact.id).await,
            result => result,
        }?;
        let stored = group::stored(contact.id, false).await?;
        event::dispatch(PrimaryContactChanged {
            contact: stored.clone(),
            previous,
        })
        .await?;
        Ok(stored)
    }

    async fn attempt(id: i64) -> Result<Option<Contact>> {
        group::transaction(async || {
            let stored = group::lock_with(group::stored(id, false).await?).await?;
            if stored.is_trashed() {
                return Err(ContactsError::PrimaryTrashed);
            }
            let siblings = group::of(&stored, None)
                .filter(Contact::id.ne(stored.id))
                .filter(Contact::is_primary.eq(true));
            let previous = siblings.first().await?;
            siblings.update().is_primary(false).await?;
            if !stored.is_primary {
                Contact::query()
                    .filter(Contact::id.eq(stored.id))
                    .update()
                    .is_primary(true)
                    .await?;
            }
            Ok(previous)
        })
        .await
    }
}
