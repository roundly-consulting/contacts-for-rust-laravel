//! The contract's implementation: thin methods that run an action each.

use connections_for_rust_laravel::Connection;
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;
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
#[derive(Debug, Clone, Copy, Default)]
pub struct ContactsManager;

#[async_trait]
impl ContactsApi for ContactsManager {
    async fn add(&self, owner: &ModelRef, data: ContactData) -> Result<Contact> {
        AddContact::new().execute(owner, data).await
    }

    async fn sync(&self, owner: &ModelRef, kind: &str, items: Vec<ContactData>) -> Result<Vec<Contact>> {
        SyncContacts::new().execute(owner, kind, items).await
    }

    async fn update(&self, contact: &Contact, data: ContactData) -> Result<Contact> {
        UpdateContact::new().execute(contact, data).await
    }

    async fn delete(&self, contact: &Contact) -> Result<()> {
        DeleteContact::new().execute(contact).await
    }

    async fn restore(&self, contact: &Contact) -> Result<bool> {
        RestoreContact::new().execute(contact).await
    }

    async fn force_delete(&self, contact: &Contact) -> Result<()> {
        ForceDeleteContact::new().execute(contact).await
    }

    async fn set_primary(&self, contact: &Contact) -> Result<Contact> {
        SetPrimaryContact::new().execute(contact).await
    }

    async fn request_verification(&self, contact: &mut Contact) -> Result<VerificationToken> {
        RequestContactVerification::new().execute(contact).await
    }

    async fn confirm_verification(&self, contact: &Contact, token: &str) -> Result<Contact> {
        ConfirmContactVerification::new().execute(contact, token).await
    }

    async fn mark_verified(&self, contact: &Contact, at: Option<Timestamp>) -> Result<Contact> {
        VerifyContact::new().execute(contact, at).await
    }

    async fn list(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Vec<Contact>> {
        ListContacts::new().execute(owner, kind).await
    }

    async fn primary(&self, owner: &ModelRef, kind: &str) -> Result<Option<Contact>> {
        FindPrimaryContact::new().execute(owner, kind).await
    }

    async fn vcard(&self, owner: &ModelRef, name: &OwnerName) -> Result<String> {
        ExportVCard::new().execute(owner, name).await
    }

    async fn relate(
        &self,
        contact: &Contact,
        other: &ModelRef,
        kind: &str,
        meta: Map<String, Value>,
    ) -> Result<Connection> {
        RelateContact::new().execute(contact, other, kind, meta).await
    }

    async fn relations_of_kind(&self, contact: &Contact, kind: &str) -> Result<Vec<Contact>> {
        ListRelations::new().execute(contact, kind).await
    }

    async fn shared_with(&self, owner: &ModelRef) -> Result<Vec<Contact>> {
        ListSharedContacts::new().execute(owner).await
    }
}
