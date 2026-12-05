//! Boot checks: invalid settings stop the application (PHP `StrictConfigTest`,
//! `ConfigContractTest`, `BooleanConfigTest`).

mod common;

use contacts_for_rust_laravel::{ContactsConfig, KindDefinition, KindRegistry, RelationshipKinds, VerificationStyle};

#[laravel::test]
async fn the_test_application_boots() {
    common::configure()
        .create()
        .boot()
        .await
        .unwrap_or_else(|error| panic!("{error}"));
}

#[laravel::test]
async fn an_invalid_setting_stops_the_boot() {
    // A key type other than the one this build stores.
    let other_key_type = if contacts_for_rust_laravel::keys::KEY_TYPE == "uuid" {
        "ulid"
    } else {
        "uuid"
    };
    for (key, value) in [
        ("CONTACTS_TABLE", "people_contacts"),
        ("CONTACTS_KEY_TYPE", other_key_type),
        ("CONTACTS_KEY_TYPE", "string"),
    ] {
        let booted = common::configure().with_env(key, value).create().boot().await;
        assert!(booted.is_err(), "{key}={value} booted");
    }
    let booted = common::configure()
        .with_config(|config, _| {
            config.section_mut::<ContactsConfig>().types = KindRegistry::new().kind("  ", KindDefinition::new());
        })
        .create()
        .boot()
        .await;
    assert!(booted.is_err(), "a blank kind booted");
}

#[test]
fn a_malformed_environment_value_stops_the_build() {
    for (key, value) in [
        ("CONTACTS_AUTO_PRIMARY", "maybe"),
        ("CONTACTS_DEFAULT_COUNTRY_CODE", "0421"),
        ("CONTACTS_DEFAULT_COUNTRY_CODE", "12345"),
        ("CONTACTS_VERIFICATION_TTL", "0"),
        ("CONTACTS_VERIFICATION_TTL", "525601"),
        ("CONTACTS_VERIFICATION_TTL", "ten"),
        ("CONTACTS_RELATIONSHIP_KINDS", "=Label"),
    ] {
        let built = std::panic::catch_unwind(|| common::configure().with_env(key, value).create());
        assert!(built.is_err(), "{key}={value} built");
    }
}

#[laravel::test]
async fn settings_read_from_the_environment() -> laravel::Result<()> {
    let app = common::configure()
        .with_envs([
            ("CONTACTS_AUTO_PRIMARY", "false"),
            ("CONTACTS_REQUIRE_OWNER_FOR_PRIMARY", "1"),
            ("CONTACTS_DEFAULT_COUNTRY_CODE", " +421 "),
            ("CONTACTS_VERIFICATION_TTL", ""),
            ("CONTACTS_VERIFICATION_STYLE", "token"),
            ("CONTACTS_VERIFICATION_CODE_LENGTH", "8"),
            ("CONTACTS_RELATIONSHIP_KINDS", "spouse_of=Spouse,works_at"),
        ])
        .create();
    let config = app.config().section::<ContactsConfig>().clone();
    assert!(!config.auto_primary && config.require_owner_for_primary);
    assert_eq!(config.default_country_code.digits(), Some("421"));
    assert_eq!(config.default_country_code.to_string(), "421");
    assert_eq!(config.verification_ttl.get(), 60, "blank reads as the default");
    assert_eq!(config.verification_style, VerificationStyle::Token);
    assert_eq!(config.verification_code_length.get(), 8);
    assert_eq!(
        config.relationship_kinds,
        RelationshipKinds::any()
            .with("spouse_of", Some("Spouse"))
            .with("works_at", None::<String>)
    );
    assert!(config.relationship_kinds.allows("works_at") && !config.relationship_kinds.allows("x"));
    assert!(RelationshipKinds::any().allows("anything"));
    assert_eq!(config.relationship_kinds.entries().len(), 2);
    // Outside an application the defaults apply.
    let outside = tokio::spawn(async { ContactsConfig::current() })
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    assert!(outside.auto_primary);
    Ok(())
}

fn create_without_migration() -> laravel::foundation::Application {
    common::configure()
        .with_env("CONTACTS_RUN_MIGRATIONS", "false")
        .create()
}

#[laravel::test(app = create_without_migration)]
async fn the_migration_can_be_left_to_the_host(app: laravel::foundation::Application) -> laravel::Result<()> {
    let _ = &app;
    let connection = laravel::db::default_connection()?;
    assert!(connection.schema().has_table("companies").await?);
    assert!(!connection.schema().has_table("contacts").await?);
    Ok(())
}

#[laravel::test]
async fn the_build_key_type_boots_in_any_case_and_blank_means_bigint() {
    let key_type = contacts_for_rust_laravel::keys::KEY_TYPE;
    let mut spellings = vec![key_type.to_owned(), format!(" {} ", key_type.to_ascii_uppercase())];
    if key_type == "bigint" {
        spellings.push(String::new());
    }
    for value in spellings {
        let booted = common::configure()
            .with_env("CONTACTS_KEY_TYPE", value.as_str())
            .create()
            .boot()
            .await;
        assert!(booted.is_ok(), "CONTACTS_KEY_TYPE={value:?} failed");
    }
}
