//! Adding, updating, deleting and syncing contacts (PHP `AddContactActionTest`,
//! `UpdateContactActionTest`, `DeleteContactActionTest`, `SyncContactsActionTest`,
//! `ContactTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::{Company, Person};
use contacts_for_rust_laravel::models::scopes;
use contacts_for_rust_laravel::{
    Contact, ContactAdded, ContactData, ContactDeleted, ContactRestored, ContactType, ContactUpdated, ContactsError,
    HasContacts, ModelRef, contacts, contacts_of,
};
use laravel::event;
use laravel::model::{Model, create};
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

type TestResult = laravel::Result<()>;

async fn company(name: &str) -> laravel::Result<Company> {
    create!(Company { name: name }).await
}

#[laravel::test(app = common::create)]
async fn adds_a_normalized_contact(app: Application) -> TestResult {
    let _ = &app;
    let events = event::fake();
    let acme = company("Acme").await?;
    let contact = acme
        .add_contact(
            ContactData::email(" Jane@Example.COM ")
                .label("Work")
                .name("Jane")
                .category("sales")
                .meta(Map::from_iter([("source".to_owned(), json!("import"))])),
        )
        .await?;
    assert_eq!(contact.value.as_deref(), Some("jane@example.com"));
    assert_eq!(contact.kind, "email");
    assert_eq!(contact.contact_type(), ContactType::Email);
    assert_eq!(contact.label.as_deref(), Some("Work"));
    assert_eq!(contact.name, "Jane");
    assert_eq!(contact.category.as_deref(), Some("sales"));
    assert_eq!(contact.meta_map().get("source"), Some(&json!("import")));
    assert!(contact.is_primary, "the first of its kind is primary");
    assert_eq!(contact.position, 0);
    assert_eq!(contact.owner(), Some(acme.contact_owner()));
    events.assert_dispatched_where::<ContactAdded>(|event| event.contact.id == contact.id);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn stores_empty_meta_as_php_does(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let contact = acme.add_phone("+421 900 000 000", None, false).await?;
    assert_eq!(common::stored(contact.id).await.meta, Some(Value::Array(Vec::new())));
    assert_eq!(contact.value.as_deref(), Some("+421900000000"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn positions_follow_the_last_of_the_kind(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let first = acme.add_email("a@example.com", None, false).await?;
    let second = acme.add_email("b@example.com", None, false).await?;
    let phone = acme.add_phone("+421900000000", None, false).await?;
    let placed = acme
        .add_contact(ContactData::email("c@example.com").position(7))
        .await?;
    let after = acme.add_email("d@example.com", None, false).await?;
    assert_eq!((first.position, second.position, phone.position), (0, 1, 0));
    assert_eq!((placed.position, after.position), (7, 8));
    assert!(first.is_primary && !second.is_primary && phone.is_primary);
    Ok(())
}

fn create_without_auto_primary() -> Application {
    common::configure().with_env("CONTACTS_AUTO_PRIMARY", "false").create()
}

#[laravel::test(app = create_without_auto_primary)]
async fn auto_primary_can_be_switched_off(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let first = acme.add_email("a@example.com", None, false).await?;
    assert!(!first.is_primary);
    let flagged = acme.add_email("b@example.com", None, true).await?;
    assert!(flagged.is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_an_invalid_value(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    for data in [
        ContactData::email("not-an-email"),
        ContactData::phone("12"),
        ContactData::url("javascript:alert(1)"),
        ContactData::of_kind("custom", "   "),
        ContactData::email(format!("{}@example.com", "a".repeat(250))),
    ] {
        let kind = data.kind.clone();
        let error = acme.add_contact(data).await.err();
        assert!(
            matches!(&error, Some(ContactsError::InvalidValue { kind: refused }) if *refused == kind),
            "{error:?}"
        );
    }
    assert_eq!(Contact::query().count().await?, 0);
    let message = ContactsError::InvalidValue {
        kind: "email".to_owned(),
    }
    .to_string();
    assert!(!message.contains("not-an-email"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn reports_an_unsupported_owner_key(app: Application) -> TestResult {
    let _ = &app;
    let owner = ModelRef::new("company", "abc");
    let error = contacts()
        .await?
        .add(&owner, ContactData::email("a@example.com"))
        .await
        .err();
    assert!(matches!(error, Some(ContactsError::UnsupportedKey(_))), "{error:?}");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn owner_keys_are_read_only_in_their_canonical_form(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let api = contacts().await?;
    let stored = api
        .add(&ModelRef::of(&acme), ContactData::email("a@example.com"))
        .await?;
    for spelling in [
        format!("0{}", acme.id),
        format!("+{}", acme.id),
        format!(" {}", acme.id),
    ] {
        let owner = ModelRef::new("company", spelling.as_str());
        let error = api.add(&owner, ContactData::email("b@example.com")).await.err();
        assert!(
            matches!(error, Some(ContactsError::UnsupportedKey(_))),
            "{spelling}: {error:?}"
        );
        assert!(!stored.is_owned_by(&owner), "{spelling}");
    }
    assert!(stored.is_owned_by(&ModelRef::new("company", acme.id.to_string().as_str())));
    Ok(())
}

#[tokio::test]
async fn outside_an_application_the_api_is_an_error_not_a_panic() {
    let error = contacts().await.err().unwrap_or_else(|| panic!("resolved"));
    assert!(
        error.to_string().contains("needs a running Laravel Rust application"),
        "{error}"
    );
    let owner = ModelRef::new("company", "1");
    let book = contacts_for_rust_laravel::ContactBook::new(owner.clone());
    assert!(book.all().await.is_err());
    let manager = contacts_for_rust_laravel::ContactsManager;
    let error = contacts_for_rust_laravel::ContactsApi::add(&manager, &owner, ContactData::email("a@b.test"))
        .await
        .err()
        .unwrap_or_else(|| panic!("added"));
    assert!(
        error.to_string().contains("needs a running Laravel Rust application"),
        "{error}"
    );
}

#[laravel::test(app = common::create)]
async fn updates_and_normalizes(app: Application) -> TestResult {
    let _ = &app;
    let events = event::fake();
    let acme = company("Acme").await?;
    let contact = acme.add_contact(ContactData::email("a@example.com").name("A")).await?;
    let updated = contacts()
        .await?
        .update(&contact, ContactData::email(" B@Example.com ").label("Home"))
        .await?;
    assert_eq!(updated.value.as_deref(), Some("b@example.com"));
    assert_eq!(updated.label.as_deref(), Some("Home"));
    assert_eq!(updated.name, "A", "a name left out is kept");
    assert_eq!(updated.position, 0, "a position left out is kept");
    events.assert_dispatched_where::<ContactUpdated>(|event| event.contact.id == contact.id);
    let renamed = contacts()
        .await?
        .update(&updated, ContactData::email("b@example.com").name("B").position(4))
        .await?;
    assert_eq!((renamed.name.as_str(), renamed.position), ("B", 4));
    let error = contacts()
        .await?
        .update(&renamed, ContactData::email("nope"))
        .await
        .err();
    assert!(matches!(error, Some(ContactsError::InvalidValue { .. })), "{error:?}");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn updating_a_stale_copy_writes_the_stored_row(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let contact = acme.add_email("a@example.com", None, false).await?;
    let mut stale = contact.clone();
    stale.name = "Stale".to_owned();
    let updated = contacts()
        .await?
        .update(&stale, ContactData::email("b@example.com"))
        .await?;
    assert_eq!(updated.name, "");
    let gone = contacts_for_rust_laravel::actions::UpdateContact::new()
        .execute(
            &common::unsaved("email", Some("x@example.com"), None),
            ContactData::email("c@example.com"),
        )
        .await
        .err();
    assert!(matches!(gone, Some(ContactsError::NotFound(0))), "{gone:?}");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn deletes_softly_and_restores(app: Application) -> TestResult {
    let _ = &app;
    let events = event::fake();
    let acme = company("Acme").await?;
    let contact = acme.add_email("a@example.com", None, false).await?;
    contacts().await?.delete(&contact).await?;
    let trashed = common::stored(contact.id).await;
    assert!(trashed.is_trashed());
    assert!(acme.all_contacts().await?.is_empty());
    assert_eq!(Contact::only_trashed().count().await?, 1);
    assert_eq!(Contact::with_trashed().count().await?, 1);
    events.assert_dispatched_where::<ContactDeleted>(|event| event.contact.id == contact.id);

    // Deleting it again changes nothing and announces nothing.
    contacts().await?.delete(&trashed).await?;
    contacts().await?.delete(&contact).await?;
    events.assert_dispatched_times::<ContactDeleted>(1);
    assert_eq!(common::stored(contact.id).await.deleted_at, trashed.deleted_at);

    assert!(contacts().await?.restore(&trashed).await?);
    assert!(!contacts().await?.restore(&trashed).await?);
    events.assert_dispatched_times::<ContactRestored>(1);
    let restored = common::stored(contact.id).await;
    assert!(!restored.is_trashed());
    assert!(restored.is_primary);

    contacts().await?.force_delete(&restored).await?;
    assert_eq!(Contact::with_trashed().count().await?, 0);
    // As in PHP, only a soft delete announces `ContactDeleted`; a permanent one fires the
    // framework's `Deleted<Contact>` model event.
    events.assert_dispatched_times::<ContactDeleted>(1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn syncs_a_kind_to_the_given_items(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let kept = acme.add_email("keep@example.com", Some("Old"), false).await?;
    let dropped = acme.add_email("drop@example.com", None, false).await?;
    let phone = acme.add_phone("+421900000000", None, false).await?;
    let synced = acme
        .contact_book()
        .sync(
            ContactType::Email,
            vec![
                ContactData::email("new@example.com"),
                ContactData::email(" KEEP@example.com ").label("New"),
            ],
        )
        .await?;
    assert_eq!(synced.len(), 2);
    assert_eq!(synced[0].value.as_deref(), Some("new@example.com"));
    assert_eq!(synced[0].position, 0);
    assert_eq!(synced[1].id, kept.id);
    assert_eq!(synced[1].position, 1);
    assert_eq!(synced[1].label.as_deref(), Some("New"));
    assert!(common::stored(dropped.id).await.is_trashed());
    assert!(!common::stored(phone.id).await.is_trashed(), "other kinds stay");
    let emails = acme.contacts_of_type("email").await?;
    assert_eq!(
        emails.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![synced[0].id, kept.id]
    );
    assert_eq!(emails.iter().filter(|c| c.is_primary).count(), 1);
    assert!(
        emails.iter().any(|c| c.id == kept.id && c.is_primary),
        "the kept primary stays"
    );

    let error = acme
        .contact_book()
        .sync("email", vec![ContactData::email("bad")])
        .await
        .err();
    assert!(matches!(error, Some(ContactsError::InvalidValue { .. })), "{error:?}");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_primary_follows_a_sync(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let primary = acme.add_email("old@example.com", None, false).await?;
    assert!(primary.is_primary);
    // The primary is synced away: the first synced item takes the slot.
    let synced = acme
        .contact_book()
        .sync(
            "email",
            vec![ContactData::email("a@example.com"), ContactData::email("b@example.com")],
        )
        .await?;
    assert!(synced[0].is_primary, "returned as stored");
    assert!(!synced[1].is_primary);
    // A later item flagged primary takes it.
    let flagged = acme
        .contact_book()
        .sync(
            "email",
            vec![
                ContactData::email("a@example.com"),
                ContactData::email("b@example.com").primary(true),
            ],
        )
        .await?;
    assert!(!flagged[0].is_primary && flagged[1].is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn scopes_and_search(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let globex = company("Globex").await?;
    acme.add_contact(
        ContactData::email("jane@example.com")
            .name("Jane Doe")
            .category("sales"),
    )
    .await?;
    acme.add_contact(ContactData::phone("+421900000000").label("100%_off\\"))
        .await?;
    globex.add_email("other@example.com", None, false).await?;
    let loose = Contact::factory().create().await?;
    let owner = acme.contact_owner();

    let count = |condition| async move { Contact::not_trashed().filter(condition).count().await };
    assert_eq!(count(scopes::for_owner(&owner, false)).await?, 2);
    assert_eq!(count(scopes::for_owner(&owner, true)).await?, 3);
    assert_eq!(count(scopes::without_owner()).await?, 1);
    assert_eq!(count(scopes::for_category("sales")).await?, 1);
    assert_eq!(
        count(scopes::without_category()).await?,
        3 - u64::from(loose.category.is_some())
    );
    assert_eq!(count(scopes::of_type("email")).await?, 2);
    assert_eq!(count(scopes::primary()).await?, 3);
    assert_eq!(count(scopes::verified(true)).await?, 0);
    assert_eq!(count(scopes::verified(false)).await?, 4);
    assert_eq!(count(scopes::pending_verification()).await?, 0);
    assert_eq!(count(scopes::search("JANE")).await?, 1);
    assert_eq!(count(scopes::search("doe")).await?, 1);
    assert_eq!(count(scopes::search("%")).await?, 1, "wildcards match themselves");
    assert_eq!(count(scopes::search("_off\\")).await?, 1);
    assert_eq!(count(scopes::search("  ")).await?, 4, "a blank term matches all");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn lists_by_position_then_key(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let b = acme
        .add_contact(ContactData::email("b@example.com").position(1))
        .await?;
    let a = acme
        .add_contact(ContactData::email("a@example.com").position(0))
        .await?;
    let c = acme
        .add_contact(ContactData::email("c@example.com").position(1))
        .await?;
    let ids: Vec<i64> = contacts_of(&acme)
        .all()
        .await?
        .iter()
        .map(|contact| contact.id)
        .collect();
    assert_eq!(ids, vec![a.id, b.id, c.id]);
    let person = create!(Person { name: "Ann" }).await?;
    assert!(person.all_contacts().await?.is_empty(), "owners are kept apart");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_factory_builds_each_kind(app: Application) -> TestResult {
    let _ = &app;
    let acme = company("Acme").await?;
    let owner = acme.contact_owner();
    let email = Contact::factory().for_owner(&owner).email().primary().create().await?;
    let phone = Contact::factory().phone().verified().create().await?;
    let url = Contact::factory().url().create().await?;
    let address = Contact::factory().address().create().await?;
    let custom = Contact::factory().of_type("whatsapp").create().await?;
    let pending = Contact::factory().email().pending_verification().create().await?;
    assert!(email.is_owned_by(&owner) && email.is_primary);
    assert!(contacts_for_rust_laravel::validation::passes(
        ContactType::Email,
        email.value.as_deref().unwrap_or_default(),
        None
    ));
    assert!(contacts_for_rust_laravel::validation::passes(
        ContactType::Phone,
        phone.value.as_deref().unwrap_or_default(),
        None
    ));
    assert!(contacts_for_rust_laravel::validation::passes(
        ContactType::Url,
        url.value.as_deref().unwrap_or_default(),
        None
    ));
    assert!(phone.is_verified());
    assert_eq!(address.kind, "address");
    assert_eq!(
        (custom.kind.as_str(), custom.contact_type()),
        ("whatsapp", ContactType::Custom)
    );
    assert!(pending.is_pending_verification());
    let token = pending
        .verification_token
        .as_ref()
        .map_or_else(String::new, |hash| hash.as_str().to_owned());
    assert!(laravel::hash::check("123456", &token).await);
    assert_eq!(Contact::META.morph, "contact");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_verification_token_never_serialises(app: Application) -> TestResult {
    let _ = &app;
    let contact = Contact::factory().email().pending_verification().create().await?;
    let json = serde_json::to_string(&contact)?;
    assert!(!json.contains("verification_token\""), "{json}");
    assert!(!json.contains("$2y$"), "{json}");
    assert!(!format!("{contact:?}").contains("$2y$"));
    Ok(())
}
