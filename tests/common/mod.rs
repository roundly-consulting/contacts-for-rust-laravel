//! Host fixtures (`Company`, `Person`) and the test application: the addresses, connections
//! and contacts providers on an in-memory database (or the CI leg's PostgreSQL).

#![allow(dead_code)]

use std::sync::Arc;

use addresses_for_rust_laravel::AddressesServiceProvider;
use connections_for_rust_laravel::{ConnectionsServiceProvider, HasConnections};
use contacts_for_rust_laravel::{
    Contact, ContactsApi, ContactsConfig, ContactsFake, ContactsServiceProvider, HasContacts, KindDefinition,
    KindRegistry, RoutesNotificationsViaContacts, ValueRule,
};
use laravel::foundation::ApplicationBuilder;
use laravel::model::model;
use laravel::testing::prelude::*;

laravel::db::migrations!(fn fixture_migrations = "tests/migrations");

pub const DIR: &str = env!("CARGO_MANIFEST_DIR");

#[model(morph = "company")]
pub struct Company {
    pub id: i64,
    #[default]
    pub name: String,
}

impl HasContacts for Company {}
impl HasConnections for Company {}
impl RoutesNotificationsViaContacts for Company {}

#[model(table = "people", morph = "person")]
pub struct Person {
    pub id: i64,
    #[default]
    pub name: String,
}

impl HasContacts for Person {}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(DIR)
        .with_providers(|providers| {
            providers.add(AddressesServiceProvider);
            providers.add(ConnectionsServiceProvider);
            providers.add(ContactsServiceProvider);
        })
        .with_envs([
            (
                "DB_CONNECTION",
                std::env::var("DB_CONNECTION").unwrap_or_else(|_| "sqlite".to_owned()),
            ),
            (
                "DATABASE_URL",
                std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".to_owned()),
            ),
        ])
        // The owner key type of this build (bigint, or uuid / ulid with the key features).
        .with_env("CONTACTS_KEY_TYPE", contacts_for_rust_laravel::keys::KEY_TYPE)
        .with_env("BCRYPT_ROUNDS", "4")
        .with_env("QUEUE_CONNECTION", "sync")
        .with_migrations(fixture_migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}

/// The PHP contract fixture's kinds: `whatsapp` (label, icon), `telegram` (bare) and an icon
/// override on `phone`.
pub fn registry() -> KindRegistry {
    KindRegistry::new()
        .kind("whatsapp", KindDefinition::new().label("WhatsApp").icon("chat-bubble"))
        .kind("telegram", KindDefinition::new())
        .kind("phone", KindDefinition::new().icon("device-phone-mobile"))
}

/// With custom kinds: `whatsapp` checked as a phone, `telegram` as a handle.
pub fn create_with_kinds() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<ContactsConfig>().types = KindRegistry::new()
                .kind(
                    "whatsapp",
                    KindDefinition::new()
                        .label("WhatsApp")
                        .icon("chat-bubble")
                        .rules([ValueRule::Required, ValueRule::Phone]),
                )
                .kind(
                    "telegram",
                    KindDefinition::new()
                        .rule(ValueRule::Required)
                        .rule(ValueRule::MaxLength(32)),
                );
        })
        .create()
}

pub fn faked(app: &Application) -> Arc<ContactsFake> {
    let fake = Arc::new(ContactsFake::default());
    app.swap_as(Arc::clone(&fake) as Arc<dyn ContactsApi>);
    fake
}

/// The stored row, trashed or not.
pub async fn stored(id: i64) -> Contact {
    Contact::query()
        .filter(Contact::id.eq(id))
        .first()
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("contact {id} is gone"))
}

/// An unsaved contact, for the vCard builder.
pub fn unsaved(kind: &str, value: Option<&str>, label: Option<&str>) -> Contact {
    Contact {
        id: 0,
        owner_type: None,
        owner_id: None,
        kind: kind.to_owned(),
        name: String::new(),
        value: value.map(str::to_owned),
        label: label.map(str::to_owned),
        category: None,
        is_primary: false,
        position: 0,
        verified_at: None,
        verification_token: None,
        verification_expires_at: None,
        verification_attempts: 0,
        meta: None,
        created_at: None,
        updated_at: None,
        deleted_at: None,
        __connection: laravel::model::__Connection::default(),
    }
}
