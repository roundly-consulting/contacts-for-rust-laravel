//! Structured addresses on address contacts, and the cascade of a contact's addresses and
//! relationship edges (PHP `ContactAddressesTest`, `SoftDeleteCascadeTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use addresses_for_rust_laravel::{Address, AddressData, AddressesError, HasAddresses};
use common::Company;
use connections_for_rust_laravel::Connection;
use contacts_for_rust_laravel::{ContactData, ContactsError, HasContacts, contacts};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Map;

fn sk(city: &str) -> AddressData {
    AddressData::new(city, "Hlavná 1", "811 01", "SK")
}

#[laravel::test(app = common::create)]
async fn attaches_a_structured_address_and_mirrors_it(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let contact = acme
        .add_structured_address(sk("Bratislava"), Some("Office"), false)
        .await?;
    assert_eq!(contact.kind, "address");
    assert_eq!(contact.value.as_deref(), Some("Hlavná 1, 811 01 Bratislava, SK"));
    let address = contact.primary_address().await?.unwrap_or_else(|| panic!("no address"));
    assert_eq!(address.city.as_deref(), Some("Bratislava"));
    assert!(address.is_primary);
    assert_eq!(
        contact.formatted_address().await?.as_deref(),
        Some("Hlavná 1, 811 01 Bratislava, SK")
    );
    // A loose address renders its value.
    let loose = acme.add_address_contact("Somewhere 5", None, false).await?;
    assert_eq!(loose.formatted_address().await?.as_deref(), Some("Somewhere 5"));
    // The fluent builder does the same.
    let built = acme
        .contact_book()
        .structured_address(sk("Košice"))
        .label("Branch")
        .add()
        .await?;
    assert_eq!(built.value.as_deref(), Some("Hlavná 1, 811 01 Košice, SK"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_a_structured_address_on_another_kind(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let error = acme
        .add_contact(ContactData::email("a@example.com").with_address(sk("Bratislava")))
        .await
        .err();
    assert!(
        matches!(error, Some(ContactsError::StructuredAddressOnKind { ref kind }) if kind == "email"),
        "{error:?}"
    );
    let invalid = acme
        .add_structured_address(AddressData::new("Nowhere", "Somewhere 1", "00000", "ZZZZ"), None, false)
        .await
        .err();
    assert!(matches!(invalid, Some(ContactsError::Addresses(_))), "{invalid:?}");
    assert!(acme.all_contacts().await?.is_empty(), "nothing written");
    let _ = AddressesError::Ownership;
    Ok(())
}

#[laravel::test(app = common::create)]
async fn replaces_the_structured_address_on_update(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let contact = acme.add_structured_address(sk("Bratislava"), None, false).await?;
    let updated = contacts()
        .await?
        .update(&contact, ContactData::structured_address(sk("Žilina")))
        .await?;
    assert_eq!(updated.value.as_deref(), Some("Hlavná 1, 811 01 Žilina, SK"));
    let all = updated.all_addresses().await?;
    assert_eq!(all.len(), 1, "replaced, not added");
    assert_eq!(all[0].city.as_deref(), Some("Žilina"));
    // A value-only update keeps the structured address.
    let renamed = contacts()
        .await?
        .update(
            &updated,
            ContactData::address("Hlavná 1, 811 01 Žilina, SK").label("HQ"),
        )
        .await?;
    assert_eq!(renamed.all_addresses().await?.len(), 1);
    // A loose address contact gets one attached.
    let loose = acme.add_address_contact("Somewhere 5", None, false).await?;
    let attached = contacts()
        .await?
        .update(&loose, ContactData::structured_address(sk("Nitra")))
        .await?;
    assert_eq!(attached.all_addresses().await?.len(), 1);
    // Another kind is refused.
    let email = acme.add_email("a@example.com", None, false).await?;
    let error = contacts()
        .await?
        .update(&email, ContactData::email("b@example.com").with_address(sk("Nitra")))
        .await
        .err();
    assert!(
        matches!(error, Some(ContactsError::StructuredAddressOnKind { .. })),
        "{error:?}"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn syncs_structured_addresses(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    for _ in 0..2 {
        let synced = acme
            .contact_book()
            .sync("address", vec![ContactData::structured_address(sk("Bratislava"))])
            .await?;
        assert_eq!(synced.len(), 1);
    }
    let all = acme.contacts_of_type("address").await?;
    assert_eq!(all.len(), 1, "matched by its rendered value");
    assert_eq!(all[0].all_addresses().await?.len(), 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_cascade_follows_the_contact(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let contact = acme.add_structured_address(sk("Bratislava"), None, false).await?;
    let colleague = acme.add_email("a@example.com", None, false).await?;
    let extra = contact.add_address(sk("Košice")).await?;
    // Deleted on its own before the contact: it stays deleted after the restore.
    contact.address_book().delete(&extra).await?;
    contact
        .relate_to(&colleague.reference(), "colleague", Map::new())
        .await?;
    colleague
        .relate_to(&contact.reference(), "colleague", Map::new())
        .await?;
    acme.connect_to(&contact.reference(), None, None, None).await?;

    contacts().await?.delete(&contact).await?;
    assert!(contact.all_addresses().await?.is_empty());
    assert_eq!(Connection::live().count().await?, 0);
    assert!(contacts().await?.shared_with(&acme.connection_ref()).await?.is_empty());

    contacts().await?.restore(&contact).await?;
    let back = contact.all_addresses().await?;
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].city.as_deref(), Some("Bratislava"));
    assert_eq!(Connection::live().count().await?, 3);
    assert_eq!(contacts().await?.shared_with(&acme.connection_ref()).await?.len(), 1);

    contacts().await?.force_delete(&contact).await?;
    assert_eq!(
        Address::query()
            .filter(Address::addressable_type.eq("contact"))
            .filter(Address::addressable_id.eq(contact.id))
            .count()
            .await?,
        0
    );
    assert_eq!(Connection::query().count().await?, 0);
    Ok(())
}

use connections_for_rust_laravel::HasConnections;

// The model's own `delete()` (a permanent delete, as the framework's) takes the contact's
// addresses and relationship edges with it, as `force_delete` does: none is left orphaned.
#[laravel::test(app = common::create)]
async fn a_plain_model_delete_takes_the_dependents_along(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let contact = acme.add_structured_address(sk("Bratislava"), None, false).await?;
    let colleague = acme.add_email("a@example.com", None, false).await?;
    contact
        .relate_to(&colleague.reference(), "colleague", Map::new())
        .await?;
    colleague
        .relate_to(&contact.reference(), "colleague", Map::new())
        .await?;

    let id = contact.id;
    contact.delete().await?;
    assert_eq!(
        Address::query()
            .filter(Address::addressable_type.eq("contact"))
            .filter(Address::addressable_id.eq(id))
            .count()
            .await?,
        0
    );
    assert_eq!(Connection::query().count().await?, 0);
    Ok(())
}
