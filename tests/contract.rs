//! The PHP twin's contract fixtures: schema, normalisation and validation verdicts, country
//! codes, vCards, kind labels and icons, error messages and the stored verification hash.

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use contacts_for_rust_laravel::config::CountryCode;
use contacts_for_rust_laravel::normalize::normalize_with;
use contacts_for_rust_laravel::validation::{MAX_LENGTH, check};
use contacts_for_rust_laravel::{Contact, ContactType, ContactsConfig, ContactsError, HasContacts, kinds, vcard};
use laravel::hash::PasswordHash;
use laravel::model::create;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;
use serde_json::Value;

fn golden(name: &str) -> Value {
    let path = format!("{}/tests/goldens/contract/{name}", common::DIR);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("{value} is not a string"))
}

#[laravel::test(app = common::create)]
async fn the_schema_matches_the_php_twin(app: Application) -> laravel::Result<()> {
    let _ = &app;
    // The golden is the PHP twin's SQLite schema; the PostgreSQL leg checks behaviour only.
    if laravel::db::default_connection()?.driver() != laravel::db::Driver::Sqlite {
        return Ok(());
    }
    testing_for_rust_laravel::schema::assert_matches_golden(common::DIR, "contract/schema.sqlite.json", &["contacts"])
        .await
}

#[test]
fn values_normalise_and_validate_as_in_php() {
    let fixture = golden("values.json");
    let cases = fixture["cases"].as_array().unwrap_or_else(|| panic!("no cases"));
    assert!(cases.len() > 300, "{} cases", cases.len());
    for case in cases {
        let kind = ContactType::from_value_or_custom(Some(text(&case["kind"])));
        let country: Option<CountryCode> = case["country_code"]
            .as_str()
            .map(|code| code.parse().unwrap_or_else(|error| panic!("{code}: {error}")));
        let input = text(&case["input"]);
        let normalized = normalize_with(kind, input, country.as_ref().and_then(CountryCode::digits));
        assert_eq!(normalized, text(&case["normalized"]), "{case}");
        let valid = normalized.chars().count() <= MAX_LENGTH && check(&kind.rules(), &normalized);
        assert_eq!(Some(valid), case["valid"].as_bool(), "{case}");
    }
}

#[test]
fn country_codes_parse_as_in_php() {
    for case in golden("country-codes.json")["cases"].as_array().into_iter().flatten() {
        let parsed = text(&case["input"]).parse::<CountryCode>();
        if case["valid"].as_bool() == Some(true) {
            let code = parsed.unwrap_or_else(|error| panic!("{case}: {error}"));
            assert_eq!(code.digits(), case["digits"].as_str(), "{case}");
        } else {
            assert!(parsed.is_err(), "{case}");
        }
    }
}

fn create_with_registry() -> Application {
    common::configure()
        .with_config(|config, _| config.section_mut::<ContactsConfig>().types = common::registry())
        .create()
}

// `#[laravel::test]` runs async functions.
#[allow(clippy::unused_async)]
#[laravel::test(app = create_with_registry)]
async fn vcards_match_the_php_twin(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fixture = golden("vcard.json");
    let scenarios = fixture["scenarios"]
        .as_array()
        .unwrap_or_else(|| panic!("no scenarios"));
    assert_eq!(scenarios.len(), 6);
    for scenario in scenarios {
        let contacts: Vec<Contact> = scenario["contacts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|contact| {
                common::unsaved(
                    text(&contact["type"]),
                    contact["value"].as_str(),
                    contact["label"].as_str(),
                )
            })
            .collect();
        let structured = scenario["structured"].as_array().map(|parts| {
            let parts: Vec<String> = parts.iter().map(|part| text(part).to_owned()).collect();
            <[String; 5]>::try_from(parts).unwrap_or_else(|_| panic!("five parts"))
        });
        let card = vcard::build(
            &vcard::contact_lines(&contacts),
            scenario["full_name"].as_str(),
            structured,
        );
        assert_eq!(card, text(&scenario["vcard"]), "{}", scenario["name"]);
    }
    Ok(())
}

// `#[laravel::test]` runs async functions.
#[allow(clippy::unused_async)]
#[laravel::test(app = create_with_registry)]
async fn kind_labels_and_icons_match_the_php_twin(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fixture = golden("kinds.json");
    for kind in fixture["kinds"].as_array().into_iter().flatten() {
        locale::set(text(&kind["locale"]));
        let name = text(&kind["kind"]);
        assert_eq!(
            ContactType::from_value_or_custom(Some(name)).as_str(),
            text(&kind["type"]),
            "{kind}"
        );
        assert_eq!(kinds::label(name), text(&kind["label"]), "{kind}");
        assert_eq!(kinds::icon(name), text(&kind["icon"]), "{kind}");
    }
    locale::set("en");
    Ok(())
}

// `#[laravel::test]` runs async functions.
#[allow(clippy::unused_async)]
#[laravel::test(app = common::create)]
async fn defaults_and_errors_match_the_php_twin(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fixture = golden("kinds.json");
    for default in fixture["defaults"].as_array().into_iter().flatten() {
        let kind = ContactType::from_value_or_custom(Some(text(&default["type"])));
        assert_eq!(kind.label(), text(&default["label"]));
        assert_eq!(kind.icon(), text(&default["icon"]));
    }
    for language in ["en", "sk"] {
        locale::set(language);
        let errors = &fixture["errors"][language];
        assert_eq!(
            ContactsError::InvalidValue {
                kind: "whatsapp".to_owned()
            }
            .to_string(),
            text(&errors["invalid_value"])
        );
        assert_eq!(
            ContactsError::StructuredAddressOnKind {
                kind: "email".to_owned()
            }
            .to_string(),
            text(&errors["structured_address_kind"])
        );
    }
    locale::set("en");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn php_verification_hashes_check_in_rust(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fixture = golden("verification.json");
    let code = &fixture["code"];
    let token = &fixture["token"];
    assert!(laravel::hash::check(text(&code["plain"]), text(&code["hash"])).await);
    assert!(!laravel::hash::check(text(&code["wrong"]), text(&code["hash"])).await);
    assert!(laravel::hash::check(text(&token["plain"]), text(&token["hash"])).await);
    // bcrypt reads 72 bytes, in PHP as here.
    assert!(laravel::hash::check(text(&token["longer"]), text(&token["hash"])).await);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_code_php_stored_confirms_in_rust(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-05T10:00:00Z".parse::<laravel::time::Timestamp>()?);
    let fixture = golden("verification.json");
    let company = create!(common::Company { name: "Acme" }).await?;
    let contact = company.add_email("jane@example.com", None, false).await?;
    // The hash as PHP wrote it, bypassing the hashing cast: a raw column write.
    let hash = text(&fixture["code"]["hash"]).to_owned();
    Contact::query()
        .filter(Contact::id.eq(contact.id))
        .update()
        .verification_token(Some(PasswordHash::from(hash.as_str())))
        .verification_expires_at(Some("2026-12-05T11:00:00Z".parse::<laravel::time::Timestamp>()?))
        .await?;
    let pending = common::stored(contact.id).await;
    let wrong = contacts_for_rust_laravel::contacts()
        .await
        .map_err(laravel::Error::from)?
        .confirm_verification(&pending, text(&fixture["code"]["wrong"]))
        .await;
    assert!(
        matches!(wrong, Err(ContactsError::InvalidVerificationToken)),
        "{wrong:?}"
    );
    let verified = contacts_for_rust_laravel::contacts()
        .await
        .map_err(laravel::Error::from)?
        .confirm_verification(&pending, text(&fixture["code"]["plain"]))
        .await
        .map_err(laravel::Error::from)?;
    assert!(verified.is_verified());
    assert!(verified.verification_token.is_none());
    Ok(())
}
