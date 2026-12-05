//! The package's API: what [`contacts()`](crate::contacts) resolves.

use connections_for_rust_laravel::Connection;
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use serde_json::{Map, Value};

use crate::data::{ContactData, OwnerName, VerificationToken};
use crate::error::Result;
use crate::models::Contact;
use crate::verification::ContactVerification;

/// Contact books of host models: add, sync, read, write over, promote, delete and verify their
/// contacts, relate contacts to each other, and export them as a vCard. Owner-scoped calls take
/// the owner as a [`ModelRef`]; the [`ContactBook`](crate::ContactBook) handle and the
/// [`HasContacts`](crate::HasContacts) trait wrap them.
#[async_trait]
pub trait ContactsApi: Send + Sync {
    /// Adds `data` to `owner` (PHP `for($owner)->add()`).
    async fn add(&self, owner: &ModelRef, data: ContactData) -> Result<Contact>;

    /// Makes `owner`'s contacts of `kind` exactly `items`, in order (PHP `for($owner)->sync()`).
    async fn sync(&self, owner: &ModelRef, kind: &str, items: Vec<ContactData>) -> Result<Vec<Contact>>;

    /// Writes `data` over a contact.
    async fn update(&self, contact: &Contact, data: ContactData) -> Result<Contact>;

    /// Trashes a contact with its structured addresses and relationship edges.
    async fn delete(&self, contact: &Contact) -> Result<()>;

    /// Restores a trashed contact with what was trashed with it; `false` when it wasn't trashed.
    async fn restore(&self, contact: &Contact) -> Result<bool>;

    /// Deletes a contact for good, with its structured addresses and relationship edges.
    async fn force_delete(&self, contact: &Contact) -> Result<()>;

    /// Makes a contact its owner's primary contact of its kind.
    async fn set_primary(&self, contact: &Contact) -> Result<Contact>;

    /// Starts a verification of a contact's value and returns the plain token; `contact` is
    /// refreshed to the stored row, holding the new hash.
    async fn request_verification(&self, contact: &mut Contact) -> Result<VerificationToken>;

    /// Confirms a pending verification with the token the user entered.
    async fn confirm_verification(&self, contact: &Contact, token: &str) -> Result<Contact>;

    /// Marks a contact verified without a token, at `at` or now.
    async fn mark_verified(&self, contact: &Contact, at: Option<Timestamp>) -> Result<Contact>;

    /// `owner`'s live contacts by position, then key, of `kind` when given.
    async fn list(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Vec<Contact>>;

    /// `owner`'s primary contact of `kind`.
    async fn primary(&self, owner: &ModelRef, kind: &str) -> Result<Option<Contact>>;

    /// `owner`'s contacts as one vCard 3.0, headed with `name`.
    async fn vcard(&self, owner: &ModelRef, name: &OwnerName) -> Result<String>;

    /// Relates `contact` to `other` under a relationship kind.
    async fn relate(
        &self,
        contact: &Contact,
        other: &ModelRef,
        kind: &str,
        meta: Map<String, Value>,
    ) -> Result<Connection>;

    /// The live contacts `contact` is related to under `kind`.
    async fn relations_of_kind(&self, contact: &Contact, kind: &str) -> Result<Vec<Contact>>;

    /// The live contacts `owner` is connected to (one shared contact, many owners).
    async fn shared_with(&self, owner: &ModelRef) -> Result<Vec<Contact>>;

    /// The verification calls as one handle (PHP `Contacts::verification()`).
    fn verification(&self) -> ContactVerification {
        ContactVerification
    }
}
