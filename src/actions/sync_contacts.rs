use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::add_contact::AddContact;
use super::delete_contact::DeleteContact;
use super::update_contact::UpdateContact;
use super::{group, support};
use crate::data::ContactData;
use crate::error::Result;
use crate::kinds;
use crate::models::{Contact, owner_key};

/// Makes an owner's contacts of one kind exactly `items`, in order (PHP `SyncContactsAction`).
///
/// Each item is prepared as the kind at its position, then matched to a stored contact by the
/// value as it would be stored: a match is written over, anything else is added. Stored contacts
/// no item matched are deleted, the primary last, so deleting it promotes from the synced set.
/// When the primary moved, the contacts come back as stored.
#[derive(Debug, Clone, Copy, Default)]
pub struct SyncContacts {
    add: AddContact,
    update: UpdateContact,
    delete: DeleteContact,
}

impl SyncContacts {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Syncs `owner`'s contacts of `kind` to `items` and returns them in item order.
    ///
    /// # Errors
    ///
    /// The first invalid item (the items before it are written), and an owner without an
    /// integer key.
    pub async fn execute(&self, owner: &ModelRef, kind: &str, items: Vec<ContactData>) -> Result<Vec<Contact>> {
        let kind = kinds::kind_of(kind);
        let owner_id = owner_key(owner)?;
        let existing = Contact::not_trashed()
            .filter(Contact::owner_type.eq(owner.kind.as_str()))
            .filter(Contact::owner_id.eq(owner_id))
            .filter(Contact::kind.eq(kind.as_str()))
            .order_by(Contact::id)
            .get()
            .await?;
        let mut primary_moved = items.iter().any(|item| item.is_primary);
        let mut result = Vec::with_capacity(items.len());
        let mut kept = Vec::new();
        for (position, item) in (0_i64..).zip(items) {
            let data = support::prepare_sync_item(item, &kind, position)?;
            let matched = existing
                .iter()
                .find(|contact| contact.value.as_deref() == Some(data.value.as_str()));
            match matched {
                Some(matched) => {
                    result.push(self.update.execute(matched, data).await?);
                    kept.push(matched.id);
                }
                None => result.push(self.add.execute(owner, data).await?),
            }
        }
        let mut stale: Vec<&Contact> = existing.iter().filter(|contact| !kept.contains(&contact.id)).collect();
        stale.sort_by_key(|contact| contact.is_primary);
        for contact in stale {
            self.delete.execute(contact).await?;
            primary_moved = primary_moved || contact.is_primary;
        }
        if !primary_moved {
            return Ok(result);
        }
        let mut fresh = Vec::with_capacity(result.len());
        for contact in &result {
            if let Some(stored) = group::read(contact.id, false).await? {
                fresh.push(stored);
            }
        }
        Ok(fresh)
    }
}
