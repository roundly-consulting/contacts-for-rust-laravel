//! Kinds, the registry, validation rules and the national phone formats (PHP
//! `ContactTypeTest`, `CustomKindRegistryTest`, `ValidContactValueTest`, `ValidationRulesTest`,
//! `PhoneNormalizationTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::Company;
use contacts_for_rust_laravel::validation::check;
use contacts_for_rust_laravel::{
    ContactData, ContactKindRule, ContactType, ContactsError, HasContacts, ValidContactEntryValue, ValidContactValue,
    ValueRule, kinds,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::Validate;

#[test]
fn types_know_their_values() {
    assert_eq!(
        ContactType::values(),
        vec!["email", "phone", "address", "url", "social", "custom"]
    );
    assert_eq!(ContactType::from_value_or_custom(Some("whatsapp")), ContactType::Custom);
    assert_eq!(ContactType::from_value_or_custom(None), ContactType::Custom);
    assert_eq!(ContactType::options().len(), 6);
    assert_eq!(kinds::kind_of(""), "custom");
    assert_eq!(String::from(ContactType::Url), "url");
    let data = ContactData::of_kind("", "x");
    assert_eq!(
        (data.kind.as_str(), data.kind_icon()),
        ("custom", "identification".to_owned())
    );
    assert_eq!(data.rules().len(), 1);
    assert_eq!(ContactData::url("https://a.test").normalized().value, "https://a.test");
}

#[test]
fn rules_skip_blank_values_unless_required() {
    assert!(check(&[ValueRule::Email], ""));
    assert!(!check(&[ValueRule::Required, ValueRule::Email], " "));
    assert!(check(&[ValueRule::MaxLength(3)], "abc"));
    assert!(!check(&[ValueRule::MaxLength(3)], "abcd"));
    let digits = regex::Regex::new("^[0-9]+$").unwrap_or_else(|error| panic!("{error}"));
    assert!(check(&[ValueRule::Regex(digits.clone())], "123"));
    assert!(!check(&[ValueRule::Regex(digits)], "12a"));
    let custom = ValueRule::custom(|value| value.starts_with('@'));
    assert!(check(std::slice::from_ref(&custom), "@acme"));
    assert!(!check(std::slice::from_ref(&custom), "acme"));
    assert!(format!("{custom:?}").contains("Custom"));
}

#[laravel::test(app = common::create_with_kinds)]
async fn registered_kinds_check_their_own_rules(app: Application) -> laravel::Result<()> {
    let _ = &app;
    assert_eq!(
        kinds::kinds(),
        vec![
            "email", "phone", "address", "url", "social", "custom", "whatsapp", "telegram"
        ]
    );
    assert!(ValidContactValue::kind("whatsapp").passes("+421900000000"));
    assert!(!ValidContactValue::kind("whatsapp").passes("chat me"));
    assert!(ValidContactValue::kind("telegram").passes("@acme"));
    assert!(!ValidContactValue::kind("telegram").passes(&"x".repeat(33)));
    assert!(ValidContactValue::of(ContactType::Email).passes(" A@Example.com "));
    let acme = create!(Company { name: "Acme" }).await?;
    let error = acme
        .add_contact(ContactData::of_kind("telegram", "x".repeat(40)))
        .await
        .err();
    assert!(
        matches!(error, Some(ContactsError::InvalidValue { ref kind }) if kind == "telegram"),
        "{error:?}"
    );
    Ok(())
}

#[derive(Validate)]
struct Entry {
    #[validate(required, ContactKindRule)]
    r#type: String,
    #[validate(required, ValidContactEntryValue::new())]
    value: String,
}

#[derive(Validate)]
struct Email {
    #[validate(required, ValidContactValue::of(ContactType::Email))]
    email: String,
}

#[laravel::test(app = common::create_with_kinds)]
async fn validation_rules_check_host_input(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let entry = |kind: &str, value: &str| Entry {
        r#type: kind.to_owned(),
        value: value.to_owned(),
    };
    assert!(entry("email", "a@example.com").validate().await.is_ok());
    assert!(entry("whatsapp", "+421900000000").validate().await.is_ok());
    assert!(entry("whatsapp", "nope").validate().await.is_err());
    assert!(entry("email", "nope").validate().await.is_err());
    assert!(
        entry("fax", "+421900000000").validate().await.is_err(),
        "unknown kinds are refused by the kind rule"
    );
    assert!(
        Email {
            email: "a@example.com".to_owned()
        }
        .validate()
        .await
        .is_ok()
    );
    let refused = Email {
        email: "nope".to_owned(),
    }
    .validate()
    .await
    .err()
    .map(|error| format!("{error:?}"));
    assert!(refused.is_some_and(|error| error.contains("The given value is not a valid email contact.")));
    Ok(())
}

fn create_slovak() -> Application {
    common::configure()
        .with_env("CONTACTS_DEFAULT_COUNTRY_CODE", "421")
        .create()
}

#[laravel::test(app = create_slovak)]
async fn national_numbers_get_the_country_code(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let phone = acme.add_phone("0900 123 456", None, false).await?;
    assert_eq!(phone.value.as_deref(), Some("+421900123456"));
    let international = acme.add_phone("00421 900 123 457", None, false).await?;
    assert_eq!(international.value.as_deref(), Some("+421900123457"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_trunk_zero_without_a_country_code_is_refused(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let error = acme.add_phone("0900 123 456", None, false).await.err();
    assert!(matches!(error, Some(ContactsError::InvalidValue { .. })), "{error:?}");
    Ok(())
}
