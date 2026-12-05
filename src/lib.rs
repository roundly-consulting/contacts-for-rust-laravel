//! Contacts for Laravel Rust: emails, phones, URLs, addresses and custom kinds on any model,
//! with one primary per kind, ordered positions, structured addresses, verification by code or
//! token, relationships between contacts, and vCard export. The Rust twin of
//! `roundly-consulting/contacts-for-laravel`: same table, same normalisation and validation
//! verdicts, same events, same vCard bytes.
//!
//! The public API comes in three layers that run the same code:
//!
//! - [`contacts()`]: the facade stand-in, resolving the [`ContactsApi`] contract from the
//!   container (a test can swap in [`ContactsFake`]); [`contacts_of`] and [`HasContacts`] wrap
//!   it per owner;
//! - [`ContactsManager`]: the contract's implementation, for dependency injection;
//! - [`actions`]: the use cases themselves.
//!
//! Register [`ContactsServiceProvider`] after the addresses and connections providers:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(addresses_for_rust_laravel::AddressesServiceProvider);
//!     providers.add(connections_for_rust_laravel::ConnectionsServiceProvider);
//!     providers.add(contacts_for_rust_laravel::ContactsServiceProvider);
//! });
//! ```
//!
//! Laravel Rust has no global scopes: start your own queries from [`Contact::not_trashed()`].

use laravel::container::Inject;

pub mod actions;
mod book;
pub mod config;
mod contract;
pub mod data;
pub mod error;
pub mod events;
mod fake;
pub mod keys;
pub mod kinds;
mod manager;
pub mod models;
pub mod normalize;
mod provider;
pub mod rules;
pub mod testing;
mod time;
mod traits;
pub mod validation;
pub mod vcard;
mod verification;

pub use book::{ContactBook, PendingContact, contacts_of};
pub use config::{ContactsConfig, CountryCode, RelationshipKinds, VerificationStyle};
pub use contract::ContactsApi;
pub use data::{ContactData, OwnerName, VerificationToken};
pub use error::ContactsError;
pub use events::{
    ContactAdded, ContactDeleted, ContactRestored, ContactUpdated, ContactVerificationRequested, ContactVerified,
    PrimaryContactChanged,
};
pub use fake::{ContactsFake, FAKE_TOKEN};
pub use kinds::{ContactType, KindDefinition, KindRegistry, ValueRule};
pub use manager::ContactsManager;
pub use models::{Contact, ContactFactory};
pub use package_toolkit_for_rust_laravel::async_trait;
pub use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
pub use provider::ContactsServiceProvider;
pub use rules::{ContactKindRule, ValidContactEntryValue, ValidContactValue};
pub use traits::{HasContacts, RoutesNotificationsViaContacts};
pub use verification::ContactVerification;

/// The translation namespace: `contacts::errors.invalid_value`.
pub const NAMESPACE: &str = "contacts";

/// The application's contacts API (the PHP `Contacts` facade): the manager, or the fake a test
/// swapped in.
///
/// # Errors
///
/// [`NoApplication`](package_toolkit_for_rust_laravel::app::NoApplication) (wrapped in
/// [`ContactsError::Framework`]) outside a running application, never a panic; the container's
/// error when the provider isn't registered.
pub async fn contacts() -> Result<Inject<dyn ContactsApi>, ContactsError> {
    Ok(package_toolkit_for_rust_laravel::app::resolve::<dyn ContactsApi>().await?)
}
