//! Shared steps: the preflight every add, update and sync runs (the PHP twin's
//! `ContactPreflight`), the structured address a contact mirrors (`ContactAddressFormatter`),
//! and the cascade of a contact's addresses and relationship edges.

use addresses_for_rust_laravel::actions::{ForceDeleteAddress, RestoreAddress};
use addresses_for_rust_laravel::{Address, AddressData, addresses};
use connections_for_rust_laravel::{Connection, connections};
use laravel::db::Condition;
use laravel::model::{Model, update};
use laravel::time::Timestamp;

use crate::data::ContactData;
use crate::error::{ContactsError, Result};
use crate::kinds::ContactType;
use crate::models::Contact;
use crate::normalize::php_trim;
use crate::validation;

/// Checks and normalises `data`: a structured address only on the address kind (rendered into
/// a blank value), the value normalised, then validated for its kind.
pub(crate) fn prepare(mut data: ContactData) -> Result<ContactData> {
    if let Some(address) = &data.address {
        if data.contact_type != ContactType::Address {
            return Err(ContactsError::StructuredAddressOnKind { kind: data.kind });
        }
        if php_trim(&data.value).is_empty() {
            data.value = format_address(address)?;
        }
    }
    let data = data.normalized();
    if !validation::passes(data.contact_type, &data.value, Some(&data.kind)) {
        return Err(ContactsError::InvalidValue { kind: data.kind });
    }
    Ok(data)
}

/// A sync item as `kind` at `position`, prepared.
pub(crate) fn prepare_sync_item(item: ContactData, kind: &str, position: i64) -> Result<ContactData> {
    prepare(ContactData {
        contact_type: ContactType::from_value_or_custom(Some(kind)),
        kind: kind.to_owned(),
        position: Some(position),
        ..item
    })
}

/// The single-line form a structured address is stored under (`Address::formatted()`).
pub(crate) fn format_address(data: &AddressData) -> Result<String> {
    let data = data.validated()?;
    Ok(Address {
        id: 0,
        addressable_type: String::new(),
        addressable_id: 0,
        is_primary: data.is_primary,
        kind: data.kind.clone().unwrap_or_default(),
        name: data.name.clone(),
        city: Some(data.city.clone()),
        street: Some(data.street.clone()),
        postal_code: Some(data.postal_code.clone()),
        country_iso: Some(data.country_iso.clone()),
        meta: data.meta.clone(),
        created_at: None,
        updated_at: None,
        deleted_at: None,
        __connection: laravel::model::__Connection::default(),
    }
    .formatted(", "))
}

/// Attaches `data` to the contact as its primary structured address and mirrors its form into
/// the value.
pub(crate) async fn attach(contact: Contact, data: &AddressData) -> Result<Contact> {
    let address = addresses()
        .await?
        .add(&contact.reference(), data.clone().primary(true))
        .await?;
    mirror(contact, &address).await
}

/// Writes `data` over the contact's structured address (its primary one, else the one whose
/// form is the value it mirrored), or attaches it when there is none.
pub(crate) async fn replace(contact: Contact, data: &AddressData, mirrored: Option<&str>) -> Result<Contact> {
    let api = addresses().await?;
    let owner = contact.reference();
    let current = match api.primary(&owner, None).await? {
        Some(address) => Some(address),
        None => api
            .all(&owner)
            .await?
            .into_iter()
            .find(|address| mirrored.is_some_and(|mirrored| address.formatted(", ") == mirrored)),
    };
    let Some(current) = current else {
        return attach(contact, data).await;
    };
    let address = api.update(&current, data.clone().primary(true)).await?;
    mirror(contact, &address).await
}

async fn mirror(mut contact: Contact, address: &Address) -> Result<Contact> {
    let formatted = address.formatted(", ");
    if !formatted.is_empty() && contact.value.as_deref() != Some(formatted.as_str()) {
        update!(contact { value: Some(formatted) }).await?;
    }
    Ok(contact)
}

fn addresses_of(contact: &Contact) -> laravel::db::Builder<Address> {
    Address::query()
        .filter(Address::addressable_type.eq(Contact::META.morph))
        .filter(Address::addressable_id.eq(contact.id))
}

fn edges_of(contact: &Contact) -> Condition {
    (Connection::connector_type.eq(Contact::META.morph) & Connection::connector_id.eq(contact.id))
        | (Connection::connectable_type.eq(Contact::META.morph) & Connection::connectable_id.eq(contact.id))
}

/// Trashes the contact's live addresses and relationship edges, stamped with the contact's
/// own deletion time: that shared stamp is how a restore tells what went down with the contact
/// from what was deleted before.
pub(crate) async fn trash_dependents(contact: &Contact, stamp: Timestamp) -> Result<()> {
    addresses_of(contact)
        .filter(Address::deleted_at.is_null())
        .update()
        .deleted_at(Some(stamp))
        .await?;
    Connection::query()
        .filter(Connection::deleted_at.is_null())
        .filter(edges_of(contact))
        .update()
        .deleted_at(Some(stamp))
        .await?;
    Ok(())
}

/// Restores what [`trash_dependents`] trashed with `stamp`.
pub(crate) async fn restore_dependents(contact: &Contact, stamp: Timestamp) -> Result<()> {
    let trashed = addresses_of(contact)
        .filter(Address::deleted_at.eq(stamp))
        .order_by(Address::id)
        .get()
        .await?;
    for address in &trashed {
        RestoreAddress::new().execute(address).await?;
    }
    Connection::query()
        .filter(Connection::deleted_at.eq(stamp))
        .filter(edges_of(contact))
        .update()
        .deleted_at(None::<laravel::time::Timestamp>)
        .await?;
    Ok(())
}

/// Deletes the contact's addresses and relationship edges for good, trashed ones included.
pub(crate) async fn force_delete_dependents(contact: &Contact) -> Result<()> {
    let all = addresses_of(contact).order_by(Address::id).get().await?;
    for address in &all {
        ForceDeleteAddress::new().execute(address).await?;
    }
    Connection::query().filter(edges_of(contact)).delete().await?;
    Ok(())
}

/// Drops the connections' cached permission answers after edges changed underneath them.
pub(crate) async fn flush_connection_cache() -> Result<()> {
    connections().await?.flush_cache().await;
    Ok(())
}
