//! Test assertions for host applications (PHP `ContactExpectations`), read from the database.

use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::kinds::{self, ContactType};
use crate::models::Contact;

async fn stored(owner: &ModelRef) -> Vec<Contact> {
    Contact::of_owner(owner)
        .unwrap_or_else(|error| panic!("{error}"))
        .get()
        .await
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Asserts that `owner` has a live contact of `kind`.
///
/// # Panics
///
/// When it hasn't, or the query fails.
pub async fn assert_has_contact_of_type(owner: &ModelRef, kind: impl AsRef<str>) {
    let kind = kinds::kind_of(kind);
    let found = stored(owner).await.iter().any(|contact| contact.kind == kind);
    assert!(found, "Failed asserting that the model has a [{kind}] contact.");
}

/// Asserts that `owner` has a live primary contact of `kind`, holding `value` (normalised for
/// the kind) when given.
///
/// # Panics
///
/// When it hasn't, or the query fails.
pub async fn assert_has_primary_contact(owner: &ModelRef, kind: impl AsRef<str>, value: Option<&str>) {
    let kind = kinds::kind_of(kind);
    let contacts = stored(owner).await;
    let primary = contacts
        .iter()
        .find(|contact| contact.is_primary && contact.kind == kind);
    let Some(primary) = primary else {
        panic!("Failed asserting that the model has a primary [{kind}] contact.");
    };
    if let Some(value) = value {
        let expected = ContactType::from_value_or_custom(Some(&kind)).normalize(value);
        assert_eq!(
            primary.value.as_deref(),
            Some(expected.as_str()),
            "Failed asserting the primary [{kind}] contact's value."
        );
    }
}

/// Asserts that `owner` has a live primary email, `value` (normalised) when given.
///
/// # Panics
///
/// When it hasn't, or the query fails.
pub async fn assert_has_primary_email(owner: &ModelRef, value: Option<&str>) {
    assert_has_primary_contact(owner, ContactType::Email, value).await;
}

/// Asserts that `owner` has a live verified contact whose value is `value`, normalised for the
/// contact's own type.
///
/// # Panics
///
/// When it hasn't, or the query fails.
pub async fn assert_has_verified_contact(owner: &ModelRef, value: &str) {
    let found = stored(owner).await.iter().any(|contact| {
        contact.is_verified() && contact.value.as_deref() == Some(contact.contact_type().normalize(value).as_str())
    });
    assert!(
        found,
        "Failed asserting that the model has a verified contact of that value."
    );
}
