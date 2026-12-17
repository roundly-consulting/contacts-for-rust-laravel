//! UUID and ULID owner keys (the `uuid-keys` / `ulid-keys` builds, PHP `MorphKeyTypeTest`): the
//! owner column holds the host's string key, compared in its canonical spelling only.

#![cfg(any(feature = "uuid-keys", feature = "ulid-keys"))]

mod common;

use std::sync::Arc;

use contacts_for_rust_laravel::keys::{self, KEY_TYPE, OwnerKey};
use contacts_for_rust_laravel::models::scopes;
use contacts_for_rust_laravel::{
    Contact, ContactBook, ContactData, ContactType, ContactsApi, ContactsError, ContactsFake, ModelRef, contacts,
};
use laravel::testing::prelude::*;

#[cfg(feature = "uuid-keys")]
fn new_key() -> OwnerKey {
    laravel::str::uuid7()
}

#[cfg(feature = "ulid-keys")]
fn new_key() -> OwnerKey {
    laravel::str::ulid()
}

fn owner(key: OwnerKey) -> ModelRef {
    ModelRef::new("company", key)
}

#[laravel::test(app = common::create)]
async fn stores_and_reads_contacts_of_a_string_keyed_owner(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (acme, globex) = (owner(new_key()), owner(new_key()));
    let api = contacts().await?;
    let email = api.add(&acme, ContactData::email("Office@Acme.test")).await?;
    api.add(&acme, ContactData::phone("+421 900 000 000")).await?;
    api.add(&globex, ContactData::email("office@globex.test")).await?;

    assert_eq!(email.owner(), Some(acme.clone()));
    assert!(email.is_primary, "the first email is primary");
    assert!(email.is_owned_by(&acme));
    assert!(!email.is_owned_by(&globex));
    assert_eq!(api.list(&acme, None).await?.len(), 2);
    assert_eq!(Contact::of_owner(&acme)?.get().await?.len(), 2);
    let stored = Contact::not_trashed()
        .filter(scopes::for_owner(&acme, false))
        .get()
        .await?;
    assert_eq!(stored.len(), 2);
    assert_eq!(
        api.primary(&acme, "email").await?.map(|contact| contact.id),
        Some(email.id)
    );

    let synced = api
        .sync(
            &acme,
            "email",
            vec![ContactData::email("a@acme.test"), ContactData::email("b@acme.test")],
        )
        .await?;
    assert_eq!(synced.len(), 2);
    let second = api.set_primary(&synced[1]).await?;
    assert!(second.is_primary);
    assert_eq!(
        api.primary(&acme, "email").await?.map(|contact| contact.id),
        Some(second.id)
    );
    assert_eq!(
        ContactBook::new(globex.clone()).all().await?.len(),
        1,
        "another owner's contacts are untouched"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn only_the_canonical_spelling_names_an_owner(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let key = new_key();
    let acme = owner(key);
    let api = contacts().await?;
    let email = api.add(&acme, ContactData::email("office@acme.test")).await?;

    let canonical = key.to_string();
    let mut others = vec![
        format!(" {canonical}"),
        format!("{{{canonical}}}"),
        "5".to_owned(),
        "acme".to_owned(),
    ];
    if KEY_TYPE == "uuid" {
        others.push(canonical.to_ascii_uppercase());
        others.push(canonical.replace('-', ""));
    } else {
        // A ULID reads in either case, never mixed.
        assert!(email.is_owned_by(&ModelRef::new("company", canonical.to_ascii_lowercase())));
        assert!(email.is_owned_by(&ModelRef::new("company", canonical.to_ascii_uppercase())));
        // Lower case with its first letter upper case (a fixed key keeps the spelling mixed).
        others.push("01hzy3m5Q8v2n4k6r9t0w1x2y3".to_owned());
        let lower = canonical.to_ascii_lowercase();
        if let Some(at) = lower.find(|c: char| c.is_ascii_alphabetic()) {
            let mut mixed = lower.clone();
            mixed.replace_range(at..=at, &lower[at..=at].to_ascii_uppercase());
            others.push(mixed);
        }
    }
    for spelling in others {
        let other = ModelRef::new("company", spelling.as_str());
        assert!(!email.is_owned_by(&other), "{spelling}");
        assert!(keys::parse(&other).is_none(), "{spelling}");
        let refused = api.add(&other, ContactData::email("b@acme.test")).await.err();
        assert!(
            matches!(refused, Some(ContactsError::UnsupportedKey(_))),
            "{spelling}: {refused:?}"
        );
        assert!(
            Contact::not_trashed()
                .filter(scopes::for_owner(&other, false))
                .get()
                .await?
                .is_empty()
        );
    }
    assert!(keys::parse(&ModelRef::new("company", 5)).is_none(), "an integer key");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_fake_records_string_keyed_owners(app: Application) -> laravel::Result<()> {
    let fake = Arc::new(ContactsFake::default());
    app.swap_as(Arc::clone(&fake) as Arc<dyn ContactsApi>);
    let acme = owner(new_key());
    let added = contacts()
        .await?
        .add(&acme, ContactData::new(ContactType::Url, "acme.test"))
        .await?;
    assert_eq!(added.owner(), Some(acme.clone()));
    fake.assert_added_where(|data, owner| data.value == "acme.test" && *owner == acme);
    Ok(())
}

/// Q28: a ULID owner key is stored lower case, as PHP's `HasUlids` writes it, so a row PHP wrote is
/// found however the caller spells the key.
#[cfg(feature = "ulid-keys")]
#[laravel::test(app = common::create)]
async fn ulid_owner_keys_are_stored_and_matched_lower_case(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let key = new_key().to_string();
    let upper = ModelRef::new("company", key.to_ascii_uppercase());
    let email = contacts()
        .await?
        .add(&upper, ContactData::email("office@acme.test"))
        .await?;
    let stored: Vec<String> = laravel::db::table("contacts")
        .select(["owner_id"])
        .pluck("owner_id")
        .await?;
    assert_eq!(stored, vec![key.to_ascii_lowercase()]);
    let lower = ModelRef::new("company", key.to_ascii_lowercase());
    assert_eq!(email.owner(), Some(lower.clone()));
    assert_eq!(ContactBook::new(lower).all().await?.len(), 1);
    assert_eq!(ContactBook::new(upper).all().await?.len(), 1);
    Ok(())
}
