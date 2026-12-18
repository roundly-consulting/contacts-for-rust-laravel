//! One primary per owner and kind (PHP `PrimaryContactTest`, `PrimaryInvariantTest`,
//! `PrimaryConcurrencyTest`, `SetPrimaryContactActionTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::Company;
use contacts_for_rust_laravel::{Contact, ContactData, ContactsError, HasContacts, PrimaryContactChanged, contacts};
use laravel::event;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn primaries(kind: &str) -> laravel::Result<Vec<i64>> {
    Contact::not_trashed()
        .filter(Contact::kind.eq(kind))
        .filter(Contact::is_primary.eq(true))
        .order_by(Contact::id)
        .pluck(Contact::id)
        .await
}

#[laravel::test(app = common::create)]
async fn keeps_one_primary_per_kind_and_owner(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    let acme = create!(Company { name: "Acme" }).await?;
    let first = acme.add_email("a@example.com", None, false).await?;
    let second = acme.add_email("b@example.com", None, false).await?;
    let promoted = contacts().await?.set_primary(&second).await?;
    assert!(promoted.is_primary);
    assert_eq!(primaries("email").await?, vec![second.id]);
    events.assert_dispatched_where::<PrimaryContactChanged>(|event| {
        event.contact.id == second.id && event.previous.as_ref().is_some_and(|previous| previous.id == first.id)
    });
    // Kinds are isolated.
    let phone = acme.add_phone("+421900000000", None, false).await?;
    assert!(phone.is_primary);
    assert_eq!(primaries("email").await?, vec![second.id]);
    // Promoting the primary again keeps it and still announces it.
    contacts().await?.set_primary(&promoted).await?;
    assert_eq!(primaries("email").await?, vec![second.id]);
    events.assert_dispatched_where::<PrimaryContactChanged>(|event| {
        event.contact.id == second.id && event.previous.is_none()
    });
    Ok(())
}

#[laravel::test(app = common::create)]
async fn owners_have_their_own_primaries(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let globex = create!(Company { name: "Globex" }).await?;
    let a = acme.add_email("a@example.com", None, false).await?;
    let b = globex.add_email("b@example.com", None, false).await?;
    assert!(a.is_primary && b.is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_a_trashed_contact(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let primary = acme.add_email("a@example.com", None, false).await?;
    let other = acme.add_email("b@example.com", None, false).await?;
    contacts().await?.delete(&other).await?;
    let trashed = common::stored(other.id).await;
    let error = contacts().await?.set_primary(&trashed).await.err();
    assert!(matches!(error, Some(ContactsError::PrimaryTrashed)), "{error:?}");
    // A copy read before the delete is refused under the lock too.
    let error = contacts().await?.set_primary(&other).await.err();
    assert!(matches!(error, Some(ContactsError::PrimaryTrashed)), "{error:?}");
    assert_eq!(primaries("email").await?, vec![primary.id]);
    Ok(())
}

fn create_requiring_owners() -> Application {
    common::configure()
        .with_env("CONTACTS_REQUIRE_OWNER_FOR_PRIMARY", "true")
        .create()
}

#[laravel::test(app = create_requiring_owners)]
async fn owner_less_primaries_can_be_refused(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let loose = Contact::factory().email().create().await?;
    let error = contacts().await?.set_primary(&loose).await.err();
    assert!(matches!(error, Some(ContactsError::PrimaryRequiresOwner)), "{error:?}");
    // Nor is one promoted when an owner-less primary is deleted.
    let primary = Contact::factory().email().primary().create().await?;
    contacts().await?.delete(&primary).await?;
    assert!(!common::stored(loose.id).await.is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn owner_less_contacts_share_one_group(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let first = Contact::factory().email().create().await?;
    let second = Contact::factory().email().create().await?;
    contacts().await?.set_primary(&first).await?;
    contacts().await?.set_primary(&second).await?;
    assert_eq!(primaries("email").await?, vec![second.id]);
    contacts().await?.delete(&second).await?;
    assert_eq!(
        primaries("email").await?,
        vec![first.id],
        "promotes among owner-less contacts"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn deleting_the_primary_promotes_by_position(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let primary = acme
        .add_contact(ContactData::email("a@example.com").position(0))
        .await?;
    let later = acme
        .add_contact(ContactData::email("b@example.com").position(5))
        .await?;
    let earlier = acme
        .add_contact(ContactData::email("c@example.com").position(2))
        .await?;
    contacts().await?.delete(&primary).await?;
    assert_eq!(primaries("email").await?, vec![earlier.id]);
    // Restored, the old primary comes back plain: the slot is taken.
    contacts().await?.restore(&primary).await?;
    assert!(!common::stored(primary.id).await.is_primary);
    assert_eq!(primaries("email").await?, vec![earlier.id]);
    let _ = later;
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_restored_primary_takes_an_empty_slot_back(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let primary = acme.add_email("a@example.com", None, false).await?;
    contacts().await?.delete(&primary).await?;
    contacts().await?.restore(&primary).await?;
    assert_eq!(primaries("email").await?, vec![primary.id]);
    Ok(())
}

fn create_without_auto_primary() -> Application {
    common::configure().with_env("CONTACTS_AUTO_PRIMARY", "false").create()
}

#[laravel::test(app = create_without_auto_primary)]
async fn nothing_is_promoted_without_auto_primary(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let primary = acme.add_email("a@example.com", None, true).await?;
    let other = acme.add_email("b@example.com", None, false).await?;
    contacts().await?.delete(&primary).await?;
    assert_eq!(primaries("email").await?, Vec::<i64>::new());
    // A kind change keeps one primary but promotes nothing.
    let flagged = acme.add_phone("+421900000000", None, true).await?;
    let moved = contacts()
        .await?
        .update(&other, ContactData::phone("+421900000001"))
        .await?;
    assert!(!moved.is_primary);
    assert_eq!(primaries("phone").await?, vec![flagged.id]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn moving_kinds_hands_the_slots_over(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let email = acme.add_email("a@example.com", None, false).await?;
    let next = acme.add_email("b@example.com", None, false).await?;
    let phone = acme.add_phone("+421900000000", None, false).await?;
    // The email primary moves into phone, which has a primary: it is demoted, and the next
    // email takes the email slot.
    let moved = contacts()
        .await?
        .update(&email, ContactData::phone("+421900000009"))
        .await?;
    assert!(!moved.is_primary);
    assert_eq!(primaries("phone").await?, vec![phone.id]);
    assert_eq!(primaries("email").await?, vec![next.id]);
    // The primary phone moves into url, which is empty: it keeps its flag, and the next phone
    // is promoted.
    let url = contacts()
        .await?
        .update(&phone, ContactData::url("https://example.com"))
        .await?;
    assert!(url.is_primary);
    assert_eq!(primaries("phone").await?, vec![moved.id]);
    // A plain contact moved into an empty kind becomes its primary.
    let social = contacts()
        .await?
        .update(&next, ContactData::of_kind("social", "@acme"))
        .await?;
    assert!(social.is_primary);
    // And one asked to be primary in a kind with one takes it.
    let other_url = acme.add_url("https://other.example.com", None, false).await?;
    let asked = contacts()
        .await?
        .update(&other_url, ContactData::url("https://asked.example.com").primary(true))
        .await?;
    assert!(asked.is_primary);
    assert_eq!(primaries("url").await?, vec![other_url.id]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_database_refuses_a_second_live_primary(app: Application) -> laravel::Result<()> {
    let _ = &app;
    // MySQL has no partial indexes: there the promotion's lock alone keeps one primary (PHP's
    // `update_contacts_table_with_one_primary_per_kind` adds the index on PostgreSQL and SQLite only).
    if laravel::db::default_connection()?.driver() == laravel::db::Driver::MySql {
        return Ok(());
    }
    let acme = create!(Company { name: "Acme" }).await?;
    let primary = acme.add_email("a@example.com", None, false).await?;
    let other = acme.add_email("b@example.com", None, false).await?;
    let refused = Contact::query()
        .filter(Contact::id.eq(other.id))
        .update()
        .is_primary(true)
        .await;
    assert!(refused.is_err_and(|error| laravel::db::is_unique_violation(&error)));
    // Trashed primaries and other kinds don't count.
    contacts().await?.delete(&primary).await?;
    Contact::query()
        .filter(Contact::id.eq(primary.id))
        .update()
        .is_primary(true)
        .await?;
    assert_eq!(primaries("email").await?, vec![other.id]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_promotion_that_loses_a_race_runs_again(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let _primary = acme.add_email("a@example.com", None, false).await?;
    let others = [
        acme.add_email("b@example.com", None, false).await?,
        acme.add_email("c@example.com", None, false).await?,
        acme.add_email("d@example.com", None, false).await?,
    ];
    let api = contacts().await?;
    let (a, b, c) = tokio::join!(
        api.set_primary(&others[0]),
        api.set_primary(&others[1]),
        api.set_primary(&others[2]),
    );
    for result in [a, b, c] {
        result?;
    }
    assert_eq!(primaries("email").await?.len(), 1);
    Ok(())
}
