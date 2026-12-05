//! Verification by code or token (PHP `RequestContactVerificationActionTest`,
//! `ConfirmContactVerificationActionTest`, `VerificationAttemptLimitTest`,
//! `VerificationResetTest`, `TokenLengthTest`, `VerifyContactActionTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::Company;
use contacts_for_rust_laravel::{
    Contact, ContactData, ContactVerificationRequested, ContactVerified, ContactsError, HasContacts, contacts,
};
use laravel::event;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn now() -> Timestamp {
    "2026-12-05T10:00:00Z".parse().unwrap_or_else(|error| panic!("{error}"))
}

async fn contact(app: &Application) -> laravel::Result<Contact> {
    app.travel_to(now());
    let acme = create!(Company { name: "Acme" }).await?;
    Ok(acme.add_email("jane@example.com", None, false).await?)
}

#[laravel::test(app = common::create)]
async fn stores_only_a_hash_and_an_expiry(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let events = event::fake();
    let token = contact.request_verification().await?;
    assert_eq!(token.expose().len(), 6);
    assert!(token.expose().bytes().all(|byte| byte.is_ascii_digit()));
    assert_eq!(format!("{token:?}"), "VerificationToken([redacted])");
    let stored = common::stored(contact.id).await;
    let hash = stored
        .verification_token
        .as_ref()
        .map_or_else(String::new, |hash| hash.as_str().to_owned());
    assert!(hash.starts_with("$2y$"), "{hash}");
    assert_ne!(hash, token.expose());
    assert!(laravel::hash::check(token.expose(), &hash).await);
    assert_eq!(
        stored.verification_expires_at,
        Some(now() + laravel::time::SignedDuration::from_mins(60))
    );
    assert_eq!(stored.verification_attempts, 0);
    assert!(stored.is_pending_verification());
    let plain = token.expose().to_owned();
    events.assert_dispatched_where::<ContactVerificationRequested>(move |event| {
        event.contact.id == contact.id && event.plain_token.expose() == plain
    });
    Ok(())
}

fn create_with_tokens() -> Application {
    common::configure()
        .with_env("CONTACTS_VERIFICATION_STYLE", "token")
        .with_env("CONTACTS_VERIFICATION_TOKEN_LENGTH", "36")
        .with_env("CONTACTS_VERIFICATION_TTL", "5")
        .create()
}

#[laravel::test(app = create_with_tokens)]
async fn issues_hex_tokens(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let token = contacts().await?.verification().request(&mut contact).await?;
    assert_eq!(token.expose().len(), 72);
    assert!(
        token
            .expose()
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    );
    let stored = common::stored(contact.id).await;
    assert_eq!(
        stored.verification_expires_at,
        Some(now() + laravel::time::SignedDuration::from_mins(5))
    );
    // Every character counts: the last one changed fails.
    let mut wrong = token.expose().to_owned();
    let last = if wrong.ends_with('0') { "1" } else { "0" };
    wrong.replace_range(71.., last);
    let refused = contacts().await?.verification().confirm(&stored, &wrong).await.err();
    assert!(
        matches!(refused, Some(ContactsError::InvalidVerificationToken)),
        "{refused:?}"
    );
    let verified = contacts()
        .await?
        .verification()
        .confirm(&stored, token.expose())
        .await?;
    assert!(verified.is_verified());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn confirms_the_right_code(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let events = event::fake();
    let token = contact.request_verification().await?;
    let pending = common::stored(contact.id).await;
    let verified = pending.confirm_verification(token.expose()).await?;
    assert_eq!(verified.verified_at, Some(now()));
    assert!(verified.verification_token.is_none());
    assert!(verified.verification_expires_at.is_none());
    assert_eq!(verified.verification_attempts, 0);
    events.assert_dispatched_where::<ContactVerified>(|event| event.contact.id == contact.id);
    // Confirming a verified contact returns it as it is.
    let again = verified.confirm_verification("anything").await?;
    assert_eq!(again.verified_at, verified.verified_at);
    events.assert_dispatched_times::<ContactVerified>(1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_wrong_missing_and_expired_tokens(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let missing = contact.confirm_verification("123456").await.err();
    assert!(
        matches!(missing, Some(ContactsError::InvalidVerificationToken)),
        "{missing:?}"
    );
    let token = contact.request_verification().await?;
    let pending = common::stored(contact.id).await;
    let wrong = format!(
        "{:06}",
        (token.expose().parse::<u32>().unwrap_or_default() + 1) % 1_000_000
    );
    let refused = pending.confirm_verification(&wrong).await.err();
    assert!(
        refused.as_ref().is_some_and(ContactsError::is_invalid_token),
        "{refused:?}"
    );
    assert_eq!(common::stored(contact.id).await.verification_attempts, 1);
    app.travel_to(now() + laravel::time::SignedDuration::from_mins(61));
    let expired = pending.confirm_verification(token.expose()).await.err();
    assert!(
        matches!(expired, Some(ContactsError::VerificationExpired)),
        "{expired:?}"
    );
    assert_eq!(
        common::stored(contact.id).await.verification_attempts,
        1,
        "no attempt spent"
    );
    Ok(())
}

fn create_with_three_attempts() -> Application {
    common::configure()
        .with_env("CONTACTS_VERIFICATION_MAX_ATTEMPTS", "3")
        .create()
}

#[laravel::test(app = create_with_three_attempts)]
async fn voids_the_code_after_the_last_attempt(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let token = contact.request_verification().await?;
    let pending = common::stored(contact.id).await;
    let wrong = if token.expose() == "000000" { "000001" } else { "000000" };
    for _ in 0..2 {
        let refused = pending.confirm_verification(wrong).await.err();
        assert!(
            matches!(refused, Some(ContactsError::InvalidVerificationToken)),
            "{refused:?}"
        );
    }
    let last = pending.confirm_verification(wrong).await.err();
    assert!(
        matches!(last, Some(ContactsError::VerificationAttemptsExceeded)),
        "{last:?}"
    );
    assert_eq!(
        last.map(|error| laravel::Error::from(error).status().as_u16()),
        Some(429)
    );
    let voided = common::stored(contact.id).await;
    assert!(voided.verification_token.is_none());
    // The stale copy can't keep guessing, not even with the right code.
    let stale = pending.confirm_verification(token.expose()).await.err();
    assert!(
        matches!(stale, Some(ContactsError::InvalidVerificationToken)),
        "{stale:?}"
    );
    // A new request restores the budget.
    let fresh = contact.request_verification().await?;
    let renewed = common::stored(contact.id).await;
    assert_eq!(renewed.verification_attempts, 0);
    assert!(renewed.confirm_verification(fresh.expose()).await?.is_verified());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_spent_budget_under_a_lowered_limit_voids_the_token(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let token = contact.request_verification().await?;
    Contact::query()
        .filter(Contact::id.eq(contact.id))
        .update()
        .verification_attempts(9)
        .await?;
    let pending = common::stored(contact.id).await;
    let refused = pending.confirm_verification(token.expose()).await.err();
    assert!(
        matches!(refused, Some(ContactsError::VerificationAttemptsExceeded)),
        "{refused:?}"
    );
    assert!(common::stored(contact.id).await.verification_token.is_none());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_replaced_token_refuses_the_old_one(app: Application) -> laravel::Result<()> {
    let mut contact = contact(&app).await?;
    let old = contact.request_verification().await?;
    let stale = common::stored(contact.id).await;
    contact.request_verification().await?;
    let refused = stale.confirm_verification(old.expose()).await.err();
    assert!(
        matches!(refused, Some(ContactsError::InvalidVerificationToken)),
        "{refused:?}"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn changing_the_value_drops_the_verification(app: Application) -> laravel::Result<()> {
    let contact = contact(&app).await?;
    let verified = contacts().await?.mark_verified(&contact, None).await?;
    assert!(verified.is_verified());
    // The same value after normalisation keeps it.
    let same = contacts()
        .await?
        .update(&verified, ContactData::email(" JANE@example.com "))
        .await?;
    assert!(same.is_verified());
    let mut changed = contacts()
        .await?
        .update(&same, ContactData::email("john@example.com"))
        .await?;
    assert!(!changed.is_verified());
    // A pending token for the old value dies with it.
    let token = changed.request_verification().await?;
    let pending = common::stored(contact.id).await;
    let moved = contacts()
        .await?
        .update(&pending, ContactData::phone("+421900000000"))
        .await?;
    assert!(moved.verification_token.is_none() && moved.verification_expires_at.is_none());
    let refused = pending.confirm_verification(token.expose()).await.err();
    assert!(
        matches!(refused, Some(ContactsError::InvalidVerificationToken)),
        "{refused:?}"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_low_level_write_drops_it_too_unless_it_sets_it(app: Application) -> laravel::Result<()> {
    let contact = contact(&app).await?;
    let mut verified = contacts().await?.mark_verified(&contact, None).await?;
    update!(verified {
        value: Some("john@example.com".to_owned())
    })
    .await?;
    assert!(!common::stored(contact.id).await.is_verified());
    let mut imported = common::stored(contact.id).await;
    update!(imported {
        value: Some("ann@example.com".to_owned()),
        verified_at: Some(now()),
    })
    .await?;
    assert!(common::stored(contact.id).await.is_verified());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn marks_verified_at_a_given_time(app: Application) -> laravel::Result<()> {
    let contact = contact(&app).await?;
    let events = event::fake();
    let at: Timestamp = "2026-01-02T03:04:05.678Z".parse()?;
    let verified = contacts()
        .await?
        .verification()
        .mark_verified(&contact, Some(at))
        .await?;
    assert_eq!(verified.verified_at, Some("2026-01-02T03:04:05Z".parse()?));
    let again = contacts().await?.mark_verified(&verified, None).await?;
    assert_eq!(again.verified_at, verified.verified_at);
    events.assert_dispatched_times::<ContactVerified>(1);
    Ok(())
}

#[test]
fn out_of_range_lengths_stop_the_build() {
    for (key, value) in [
        ("CONTACTS_VERIFICATION_TOKEN_LENGTH", "37"),
        ("CONTACTS_VERIFICATION_CODE_LENGTH", "73"),
        ("CONTACTS_VERIFICATION_MAX_ATTEMPTS", "0"),
        ("CONTACTS_VERIFICATION_STYLE", "emoji"),
    ] {
        let built = std::panic::catch_unwind(|| common::configure().with_env(key, value).create());
        assert!(built.is_err(), "{key}={value} built");
    }
}
