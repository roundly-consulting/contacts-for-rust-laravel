//! The README's usage example, run as written.

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::Company;
use contacts_for_rust_laravel::{ContactData, HasContacts, OwnerName, contacts};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn the_readme_example_works(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;

    // Values are normalised and validated; the first contact of a kind becomes its primary.
    let mut email = contacts()
        .await?
        .add(
            &company.contact_owner(),
            ContactData::email(" Office@Acme.test ").label("Work"),
        )
        .await?;
    company.add_phone("+421 900 123 456", Some("Mobile"), false).await?;

    assert_eq!(email.value.as_deref(), Some("office@acme.test"));
    assert!(
        company
            .primary_email()
            .await?
            .is_some_and(|primary| primary.id == email.id)
    );

    // Verify the address: deliver the code from a `ContactVerificationRequested` listener.
    let code = email.request_verification().await?;
    let verified = email.confirm_verification(code.expose()).await?;
    assert!(verified.is_verified());

    // One vCard of the company's contacts.
    let card = company.contacts_vcard(&OwnerName::full("Acme")).await?;
    assert!(card.contains("EMAIL;TYPE=work:office@acme.test"));
    Ok(())
}
