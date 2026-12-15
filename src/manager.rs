//! The contract's implementation: thin methods that run an action each.

use connections_for_rust_laravel::Connection;
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use package_toolkit_for_rust_laravel::{app, async_trait};
use serde_json::{Map, Value};

use crate::actions::{
    AddContact, ConfirmContactVerification, DeleteContact, ExportVCard, FindPrimaryContact, ForceDeleteContact,
    ListContacts, ListRelations, ListSharedContacts, RelateContact, RequestContactVerification, RestoreContact,
    SetPrimaryContact, SyncContacts, UpdateContact, VerifyContact,
};
use crate::contract::ContactsApi;
use crate::data::{ContactData, OwnerName, VerificationToken};
use crate::error::Result;
use crate::models::Contact;

/// The package's API (PHP `ContactsManager`), registered as [`ContactsApi`] by the provider.
/// Inject it, or reach it through [`contacts()`](crate::contacts) so a test's fake sees the call.
/// Outside a running application every method returns an error instead of panicking.
#[derive(Debug, Clone, Copy, Default)]
pub struct ContactsManager;

#[async_trait]
impl ContactsApi for ContactsManager {
    async fn add(&self, owner: &ModelRef, data: ContactData) -> Result<Contact> {
        running()?;
        AddContact::new().execute(owner, data).await
    }

    async fn sync(&self, owner: &ModelRef, kind: &str, items: Vec<ContactData>) -> Result<Vec<Contact>> {
        running()?;
        SyncContacts::new().execute(owner, kind, items).await
    }

    async fn update(&self, contact: &Contact, data: ContactData) -> Result<Contact> {
        running()?;
        UpdateContact::new().execute(contact, data).await
    }

    async fn delete(&self, contact: &Contact) -> Result<()> {
        running()?;
        DeleteContact::new().execute(contact).await
    }

    async fn restore(&self, contact: &Contact) -> Result<bool> {
        running()?;
        Box::pin(RestoreContact::new().execute(contact)).await
    }

    async fn force_delete(&self, contact: &Contact) -> Result<()> {
        running()?;
        ForceDeleteContact::new().execute(contact).await
    }

    async fn set_primary(&self, contact: &Contact) -> Result<Contact> {
        running()?;
        SetPrimaryContact::new().execute(contact).await
    }

    async fn request_verification(&self, contact: &mut Contact) -> Result<VerificationToken> {
        running()?;
        RequestContactVerification::new().execute(contact).await
    }

    async fn confirm_verification(&self, contact: &Contact, token: &str) -> Result<Contact> {
        running()?;
        ConfirmContactVerification::new().execute(contact, token).await
    }

    async fn mark_verified(&self, contact: &Contact, at: Option<Timestamp>) -> Result<Contact> {
        running()?;
        VerifyContact::new().execute(contact, at).await
    }

    async fn list(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Vec<Contact>> {
        running()?;
        ListContacts::new().execute(owner, kind).await
    }

    async fn primary(&self, owner: &ModelRef, kind: &str) -> Result<Option<Contact>> {
        running()?;
        FindPrimaryContact::new().execute(owner, kind).await
    }

    async fn vcard(&self, owner: &ModelRef, name: &OwnerName) -> Result<String> {
        running()?;
        ExportVCard::new().execute(owner, name).await
    }

    async fn relate(
        &self,
        contact: &Contact,
        other: &ModelRef,
        kind: &str,
        meta: Map<String, Value>,
    ) -> Result<Connection> {
        running()?;
        RelateContact::new().execute(contact, other, kind, meta).await
    }

    async fn relations_of_kind(&self, contact: &Contact, kind: &str) -> Result<Vec<Contact>> {
        running()?;
        ListRelations::new().execute(contact, kind).await
    }

    async fn shared_with(&self, owner: &ModelRef) -> Result<Vec<Contact>> {
        running()?;
        ListSharedContacts::new().execute(owner).await
    }
}

/// Every call reads the database: an error, not a panic, outside a running application.
fn running() -> Result<()> {
    Ok(app::ensure_running("ContactsManager")?)
}
