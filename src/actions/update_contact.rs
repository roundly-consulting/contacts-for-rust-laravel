use laravel::event;
use laravel::model::update;

use super::promote_next_primary_contact::PromoteNextPrimaryContact;
use super::set_primary_contact::SetPrimaryContact;
use super::{group, support};
use crate::data::ContactData;
use crate::error::Result;
use crate::events::ContactUpdated;
use crate::models::Contact;

/// Writes new data over a contact (PHP `UpdateContactAction`).
///
/// The value is normalised and validated first. The kind, value, label, category and meta are
/// replaced; the name and position only when given. The data is written onto the stored row,
/// read under a lock, so a stale copy can't skip a column. A changed value or kind drops the
/// verification. Moving the primary to another kind hands its old kind's slot to the next
/// contact there, and it stays primary in the new kind only when that kind has none. A
/// structured address replaces the contact's own (and is mirrored into the value). Dispatches
/// `ContactUpdated`; a primary flag then promotes it.
#[derive(Debug, Clone, Copy, Default)]
pub struct UpdateContact {
    set_primary: SetPrimaryContact,
    promote_next: PromoteNextPrimaryContact,
}

impl UpdateContact {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes `data` over `contact` and returns it as stored.
    ///
    /// # Errors
    ///
    /// An invalid value or address, [`ContactsError::NotFound`](crate::ContactsError::NotFound)
    /// when the row is gone.
    pub async fn execute(&self, contact: &Contact, data: ContactData) -> Result<Contact> {
        let data = support::prepare(data)?;
        let id = contact.id;
        let (mut contact, previous_kind, was_primary) = group::transaction(async || {
            let mut stored = group::stored(id, true).await?;
            let previous_kind = stored.kind_key().to_owned();
            let was_primary = stored.is_primary;
            let mirrored = stored.value.clone();
            let kind_changed = data.kind != previous_kind;
            let keeps_primary =
                was_primary && !(kind_changed && group::has_other_primary(&stored, Some(&data.kind)).await?);
            let name = data.name.clone().unwrap_or_else(|| stored.name.clone());
            let position = data.position.unwrap_or(stored.position);
            update!(stored {
                kind: data.kind.clone(),
                value: Some(data.value.clone()),
                label: data.label.clone(),
                category: data.category.clone(),
                meta: Some(data.stored_meta()),
                name: name,
                position: position,
                is_primary: keeps_primary,
            })
            .await?;
            let stored = match &data.address {
                Some(address) => support::replace(stored, address, mirrored.as_deref()).await?,
                None => stored,
            };
            Ok((stored, previous_kind, was_primary))
        })
        .await?;
        event::dispatch(ContactUpdated {
            contact: contact.clone(),
        })
        .await?;
        if data.is_primary && !contact.is_primary {
            contact = self.set_primary.execute(&contact).await?;
        }
        if contact.kind_key() != previous_kind {
            if was_primary {
                self.promote_next.execute(&contact, &previous_kind).await?;
            }
            let kind = contact.kind_key().to_owned();
            if !contact.is_primary
                && self
                    .promote_next
                    .execute(&contact, &kind)
                    .await?
                    .is_some_and(|promoted| promoted.id == contact.id)
            {
                contact = group::stored(contact.id, false).await?;
            }
        }
        Ok(contact)
    }
}
