//! The contact book, the host traits, notification routes, the vCard export and the test
//! assertions (PHP `HasContactsTest`, `PendingContactTest`, `OwnerScopedWritesTest`,
//! `RoutesNotificationsViaContactsTest`, `ContactExpectationsTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::{Company, Person};
use contacts_for_rust_laravel::testing::{
    assert_has_contact_of_type, assert_has_primary_contact, assert_has_primary_email, assert_has_verified_contact,
};
use contacts_for_rust_laravel::{
    ContactData, ContactType, ContactsError, HasContacts, OwnerName, RoutesNotificationsViaContacts, contacts,
    contacts_of,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Map, json};

#[laravel::test(app = common::create_with_kinds)]
async fn the_fluent_builder_adds_any_kind(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let book = contacts_of(&acme);
    let email = book
        .email("Office@Acme.test")
        .label("Work")
        .name("Office")
        .category("main")
        .meta(Map::from_iter([("a".to_owned(), json!(1))]))
        .primary(true)
        .add()
        .await?;
    assert_eq!(email.value.as_deref(), Some("office@acme.test"));
    let phone = book.phone("+421 900 000 000").add().await?;
    let url = book.url("https://acme.test").add().await?;
    let address = book.address("Hlavná 1").add().await?;
    let whatsapp = book.kind("whatsapp").value("+421900000001").add().await?;
    assert_eq!(whatsapp.kind, "whatsapp");
    assert_eq!(whatsapp.kind_label(), "WhatsApp");
    assert_eq!(whatsapp.kind_icon(), "chat-bubble");
    let refused = book.kind("whatsapp").value("not a phone").add().await.err();
    assert!(
        matches!(refused, Some(ContactsError::InvalidValue { .. })),
        "{refused:?}"
    );
    let telegram = book.kind("telegram").value("@acme").add().await?;
    assert_eq!(telegram.kind_label(), "Other");
    let pending = book.kind("social").value("@acme").label("X");
    assert_eq!(pending.data().contact_type, ContactType::Social);
    pending.add().await?;
    assert_eq!(acme.all_contacts().await?.len(), 7);
    assert_eq!(acme.contacts_of_type(ContactType::Url).await?[0].id, url.id);
    assert_eq!(acme.primary_phone().await?.map(|c| c.id), Some(phone.id));
    assert_eq!(acme.primary_email().await?.map(|c| c.id), Some(email.id));
    assert_eq!(acme.primary_contact("address").await?.map(|c| c.id), Some(address.id));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn owner_scoped_writes_refuse_another_owners_contact(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let person = create!(Person { name: "Ann" }).await?;
    let theirs = person.add_email("ann@example.com", None, false).await?;
    let book = acme.contact_book();
    for result in [
        book.update(&theirs, ContactData::email("x@example.com")).await.err(),
        book.delete(&theirs).await.err(),
        book.set_primary(&theirs).await.err(),
    ] {
        assert!(matches!(result, Some(ContactsError::NotOwned)), "{result:?}");
    }
    let mine = acme.add_email("a@example.com", None, false).await?;
    let updated = book.update(&mine, ContactData::email("b@example.com")).await?;
    book.set_primary(&updated).await?;
    book.delete(&updated).await?;
    assert!(acme.all_contacts().await?.is_empty());
    assert_eq!(
        ContactsError::NotOwned.to_string(),
        "The contact does not belong to the given owner."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn owner_scoped_writes_check_the_stored_row_too(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let person = create!(Person { name: "Ann" }).await?;
    let theirs = person.add_email("ann@example.com", None, false).await?;
    let mine = acme.add_email("a@example.com", None, false).await?;
    // A copy that claims Acme as its owner but keys Ann's row.
    let mut forged = theirs.clone();
    forged.owner_type.clone_from(&mine.owner_type);
    forged.owner_id = mine.owner_id;
    let book = acme.contact_book();
    for result in [
        book.update(&forged, ContactData::email("x@example.com")).await.err(),
        book.delete(&forged).await.err(),
        book.set_primary(&forged).await.err(),
    ] {
        assert!(matches!(result, Some(ContactsError::NotOwned)), "{result:?}");
    }
    let stored = person.all_contacts().await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].value.as_deref(), Some("ann@example.com"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn routes_notifications_through_primary_contacts(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    assert_eq!(acme.route_notification_for_mail().await?, None);
    acme.add_email("office@acme.test", None, false).await?;
    acme.add_email("other@acme.test", None, false).await?;
    acme.add_phone("+421900000000", None, false).await?;
    assert_eq!(
        acme.route_notification_for_mail().await?.as_deref(),
        Some("office@acme.test")
    );
    assert_eq!(
        acme.route_notification_for_vonage().await?.as_deref(),
        Some("+421900000000")
    );
    assert_eq!(
        acme.route_notification_for_twilio().await?.as_deref(),
        Some("+421900000000")
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn exports_an_owners_vcard(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    acme.add_email("office@acme.test", Some("Work"), false).await?;
    acme.add_phone("+421900000000", Some("Mobile"), false).await?;
    let card = acme
        .contacts_vcard(&OwnerName::parts("Jana", "Nováková").prefix("Dr."))
        .await?;
    assert_eq!(
        card,
        "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Nováková;Jana;;Dr.;\r\nFN:Dr. Jana Nováková\r\n\
         EMAIL;TYPE=work:office@acme.test\r\nTEL;TYPE=cell:+421900000000\r\nEND:VCARD\r\n"
    );
    let full = acme.contact_book().vcard(&OwnerName::full("Acme s.r.o.")).await?;
    assert!(full.contains("FN:Acme s.r.o.\r\n"));
    let none = acme.contact_book().vcard(&OwnerName::none()).await?;
    assert!(none.contains("N:Contact;;;;\r\nFN:Contact\r\n"));
    let single = acme.primary_email().await?.map_or_else(String::new, |c| c.to_vcard());
    assert!(single.contains("EMAIL;TYPE=work:office@acme.test"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_test_assertions_read_the_database(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let owner = acme.contact_owner();
    let email = acme.add_email("office@acme.test", None, false).await?;
    contacts().await?.mark_verified(&email, None).await?;
    assert_has_contact_of_type(&owner, ContactType::Email).await;
    assert_has_primary_contact(&owner, "email", Some(" OFFICE@acme.test ")).await;
    assert_has_primary_email(&owner, None).await;
    assert_has_verified_contact(&owner, "Office@Acme.test").await;
    let missing = tokio::spawn({
        let owner = owner.clone();
        async move { assert_has_contact_of_type(&owner, "phone").await }
    });
    assert!(missing.await.is_err());
    Ok(())
}
