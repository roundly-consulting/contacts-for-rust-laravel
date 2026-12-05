use laravel::event;
use laravel::model::create;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::set_primary_contact::SetPrimaryContact;
use super::{group, support};
use crate::config::ContactsConfig;
use crate::data::ContactData;
use crate::error::Result;
use crate::events::ContactAdded;
use crate::models::{Contact, owner_key};

/// Adds a contact to an owner (PHP `AddContactAction`).
///
/// The value is normalised and validated for its kind first. The first live contact of a kind
/// becomes the primary while `CONTACTS_AUTO_PRIMARY` is on, as does one flagged primary; a
/// contact without a position goes after the last of its kind. A structured address is attached
/// in the same transaction, as the contact's primary address, and its single-line form is
/// mirrored into the value. Dispatches `ContactAdded`, then `PrimaryContactChanged` when it
/// became the primary.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddContact {
    set_primary: SetPrimaryContact,
}

impl AddContact {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `data` to `owner` and returns the stored contact.
    ///
    /// # Errors
    ///
    /// [`ContactsError::InvalidValue`](crate::ContactsError::InvalidValue) for a value its kind
    /// refuses, [`ContactsError::StructuredAddressOnKind`](crate::ContactsError::StructuredAddressOnKind)
    /// for a structured address on another kind, an invalid address, and an owner without an
    /// integer key.
    pub async fn execute(&self, owner: &ModelRef, data: ContactData) -> Result<Contact> {
        let data = support::prepare(data)?;
        let owner_id = owner_key(owner)?;
        let of_kind = || {
            Contact::not_trashed()
                .filter(Contact::owner_type.eq(owner.kind.as_str()))
                .filter(Contact::owner_id.eq(owner_id))
                .filter(Contact::kind.eq(data.kind.as_str()))
        };
        let first_of_kind = !of_kind().exists().await?;
        let should_be_primary = data.is_primary || (first_of_kind && ContactsConfig::current().auto_primary);
        let position = match data.position {
            Some(position) => position,
            None => of_kind().max::<i64>(Contact::position).await?.map_or(0, |max| max + 1),
        };
        let contact = group::transaction(async || {
            let contact = create!(Contact {
                owner_type: Some(owner.kind.clone()),
                owner_id: Some(owner_id),
                kind: data.kind.clone(),
                name: data.name.clone().unwrap_or_default(),
                value: Some(data.value.clone()),
                label: data.label.clone(),
                category: data.category.clone(),
                position: position,
                is_primary: false,
                meta: Some(data.stored_meta()),
            })
            .await?;
            match &data.address {
                Some(address) => support::attach(contact, address).await,
                None => Ok(contact),
            }
        })
        .await?;
        event::dispatch(ContactAdded {
            contact: contact.clone(),
        })
        .await?;
        if should_be_primary {
            return self.set_primary.execute(&contact).await;
        }
        Ok(contact)
    }
}
