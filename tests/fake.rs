//! The fake (PHP `ContactsFakeTest`, `FacadeAuditRegressionTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::Company;
use contacts_for_rust_laravel::{
    Contact, ContactData, ContactType, ContactsError, FAKE_TOKEN, HasContacts, OwnerName, contacts,
};
use laravel::model::create;
use laravel::testing::prelude::*;

fn caught(check: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let error = std::panic::catch_unwind(check)
        .err()
        .unwrap_or_else(|| panic!("no panic"));
    error
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| error.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .unwrap_or_default()
}

#[laravel::test(app = common::create)]
async fn records_adds_without_writing(app: Application) -> laravel::Result<()> {
    let acme = create!(Company { name: "Acme" }).await?;
    let stored = acme.add_email("stored@example.com", None, false).await?;
    let fake = common::faked(&app);
    fake.assert_nothing_added();
    let added = acme.add_email(" New@Example.com ", Some("Work"), false).await?;
    assert!(added.id < 0);
    assert_eq!(added.value.as_deref(), Some("new@example.com"));
    assert!(!added.is_primary, "the stored email holds the slot");
    assert_eq!(added.position, stored.position + 1);
    let next = acme.add_email("next@example.com", None, false).await?;
    assert_eq!(next.position, added.position + 1);
    let phone = acme.add_phone("+421900000000", None, false).await?;
    assert!(phone.is_primary && phone.position == 0, "first of its kind");
    let address = acme
        .add_structured_address(
            addresses_for_rust_laravel::AddressData::new("Bratislava", "Hlavná 1", "811 01", "SK"),
            None,
            false,
        )
        .await?;
    assert_eq!(address.value.as_deref(), Some("Hlavná 1, 811 01 Bratislava, SK"));
    assert_eq!(Contact::query().count().await?, 1, "nothing written");
    fake.assert_added();
    fake.assert_added_where(|data, owner| data.value == " New@Example.com " && *owner == acme.contact_owner());
    assert_eq!(fake.added().len(), 4);
    let invalid = acme.add_email("nope", None, false).await.err();
    assert!(
        matches!(invalid, Some(ContactsError::InvalidValue { .. })),
        "{invalid:?}"
    );
    let message = caught(|| fake.assert_added_where(|data, _| data.value == "missing"));
    assert_eq!(message, "No matching contact was added.");
    let message = caught(|| fake.assert_nothing_added());
    assert_eq!(message, "A contact was added unexpectedly.");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn predicts_the_primary_of_a_sync(app: Application) -> laravel::Result<()> {
    let acme = create!(Company { name: "Acme" }).await?;
    acme.add_email("b@example.com", None, false).await?;
    let fake = common::faked(&app);
    let items = vec![ContactData::email("a@example.com"), ContactData::email("B@example.com")];
    let synced = acme.contact_book().sync(ContactType::Email, items.clone()).await?;
    assert_eq!(
        synced.iter().map(|c| c.is_primary).collect::<Vec<_>>(),
        vec![false, true]
    );
    assert_eq!(synced.iter().map(|c| c.position).collect::<Vec<_>>(), vec![0, 1]);
    let flagged = acme
        .contact_book()
        .sync(
            "email",
            vec![
                ContactData::email("a@example.com").primary(true),
                ContactData::email("c@example.com").primary(true),
            ],
        )
        .await?;
    assert!(!flagged[0].is_primary && flagged[1].is_primary);
    let fresh = acme
        .contact_book()
        .sync("phone", vec![ContactData::phone("+421900000000")])
        .await?;
    assert!(fresh[0].is_primary);
    fake.assert_synced(None);
    fake.assert_synced(Some("email"));
    fake.assert_synced_where(Some("phone"), |items, _| items.len() == 1);
    assert_eq!(
        caught(|| fake.assert_synced(Some("url"))),
        "No matching contacts were synced."
    );
    assert_eq!(
        caught(|| fake.assert_nothing_synced()),
        "Contacts were synced unexpectedly."
    );
    assert_eq!(Contact::query().count().await?, 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn records_every_other_call(app: Application) -> laravel::Result<()> {
    let acme = create!(Company { name: "Acme" }).await?;
    let mut contact = acme.add_email("a@example.com", None, false).await?;
    let other = acme.add_email("b@example.com", None, false).await?;
    let fake = common::faked(&app);
    let api = contacts().await?;
    fake.assert_nothing_updated();
    fake.assert_nothing_deleted();
    fake.assert_nothing_primary_set();
    fake.assert_nothing_verified();
    fake.assert_no_verification_requested();
    fake.assert_no_verification_confirmed();

    api.update(&contact, ContactData::email("c@example.com")).await?;
    acme.contact_book().set_primary(&other).await?;
    api.delete(&contact).await?;
    assert!(!api.restore(&contact).await?);
    api.force_delete(&contact).await?;
    api.mark_verified(&contact, None).await?;
    assert_eq!(contact.request_verification().await?.expose(), FAKE_TOKEN);
    contact.confirm_verification("whatever").await?;

    fake.assert_updated(Some(&contact));
    fake.assert_updated_where(None, |data| data.value == "c@example.com");
    fake.assert_primary_set(Some(&other));
    fake.assert_deleted(Some(&contact));
    fake.assert_restored(Some(&contact));
    fake.assert_force_deleted(None);
    fake.assert_verified(Some(&contact));
    fake.assert_verification_requested(Some(&contact));
    fake.assert_verification_confirmed(None);
    assert_eq!(
        caught(|| fake.assert_deleted(Some(&other))),
        "No matching contact was deleted."
    );
    assert_eq!(
        caught(|| fake.assert_updated(Some(&other))),
        "No matching contact was updated."
    );
    assert_eq!(
        caught(|| fake.assert_primary_set(Some(&contact))),
        "No matching contact was set as primary."
    );
    assert_eq!(
        caught(|| fake.assert_verified(Some(&other))),
        "No matching contact was marked verified."
    );
    assert_eq!(
        caught(|| fake.assert_verification_requested(Some(&other))),
        "No matching contact verification was requested."
    );
    assert_eq!(
        caught(|| fake.assert_verification_confirmed(Some(&other))),
        "No matching contact verification was confirmed."
    );
    assert_eq!(
        caught(|| fake.assert_restored(Some(&other))),
        "No matching contact was restored."
    );
    assert_eq!(
        caught(|| fake.assert_force_deleted(Some(&other))),
        "No matching contact was deleted for good."
    );
    assert_eq!(
        caught(|| fake.assert_nothing_updated()),
        "A contact was updated unexpectedly."
    );
    assert_eq!(
        caught(|| fake.assert_nothing_deleted()),
        "A contact was deleted unexpectedly."
    );
    assert_eq!(
        caught(|| fake.assert_nothing_primary_set()),
        "A primary contact was set unexpectedly."
    );
    assert_eq!(
        caught(|| fake.assert_nothing_verified()),
        "A contact was marked verified unexpectedly."
    );
    assert_eq!(
        caught(|| fake.assert_no_verification_requested()),
        "A contact verification was requested unexpectedly."
    );
    assert_eq!(
        caught(|| fake.assert_no_verification_confirmed()),
        "A contact verification was confirmed unexpectedly."
    );
    // Nothing reached the database.
    let stored = common::stored(contact.id).await;
    assert_eq!(stored.value.as_deref(), Some("a@example.com"));
    assert!(!stored.is_trashed() && !stored.is_verified());
    // Reads run the real code.
    assert_eq!(api.list(&acme.contact_owner(), None).await?.len(), 2);
    assert!(api.primary(&acme.contact_owner(), "email").await?.is_some());
    assert!(
        api.vcard(&acme.contact_owner(), &OwnerName::full("Acme"))
            .await?
            .contains("FN:Acme")
    );
    assert!(api.relations_of_kind(&contact, "x").await?.is_empty());
    assert!(api.shared_with(&acme.contact_owner()).await?.is_empty());
    Ok(())
}
