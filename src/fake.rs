//! A test double for the package's API.

use std::sync::{Mutex, MutexGuard, PoisonError};

use connections_for_rust_laravel::Connection;
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use serde_json::{Map, Value};

use crate::actions::support;
use crate::config::ContactsConfig;
use crate::contract::ContactsApi;
use crate::data::{ContactData, OwnerName, VerificationToken};
use crate::error::Result;
use crate::keys::OwnerKey;
use crate::kinds;
use crate::manager::ContactsManager;
use crate::models::{Contact, owner_key};
use crate::time;

/// A test double (PHP `Contacts::fake()`): no write reaches the database. Adds and syncs are
/// checked as the real ones are (normalised and validated) and answer with unsaved contacts
/// with negative ids, flagged primary and positioned as the real calls would leave them; the
/// other writes hand the contact back as it is. Each call is recorded for the assertions. Reads,
/// the vCard and relations run the real code.
///
/// ```ignore
/// let fake = Arc::new(ContactsFake::default());
/// app.swap_as(fake.clone() as Arc<dyn ContactsApi>);
/// // … run the code under test …
/// fake.assert_added_where(|data, _| data.value == "jane@example.com");
/// ```
#[derive(Debug, Default)]
pub struct ContactsFake {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    added: Vec<(ModelRef, ContactData, Contact)>,
    synced: Vec<(ModelRef, String, Vec<ContactData>)>,
    updated: Vec<(Contact, ContactData)>,
    deleted: Vec<Contact>,
    restored: Vec<Contact>,
    force_deleted: Vec<Contact>,
    primary_set: Vec<Contact>,
    verified: Vec<Contact>,
    verification_requested: Vec<Contact>,
    verification_confirmed: Vec<Contact>,
    next_id: i64,
}

/// The token a faked verification request hands out.
pub const FAKE_TOKEN: &str = "fake-token";

fn same(a: &Contact, b: &Contact) -> bool {
    a.id == b.id
}

#[track_caller]
fn recorded(recorded: &[Contact], contact: Option<&Contact>, message: &str) {
    let found = recorded
        .iter()
        .any(|candidate| contact.is_none_or(|contact| same(candidate, contact)));
    assert!(found, "{message}");
}

impl ContactsFake {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn unsaved(
        &self,
        owner: &ModelRef,
        owner_id: OwnerKey,
        data: &ContactData,
        is_primary: bool,
        position: i64,
    ) -> Contact {
        let mut state = self.state();
        state.next_id -= 1;
        Contact {
            id: state.next_id,
            owner_type: Some(owner.kind.clone()),
            owner_id: Some(owner_id),
            kind: data.kind.clone(),
            name: data.name.clone().unwrap_or_default(),
            value: Some(data.value.clone()),
            label: data.label.clone(),
            category: data.category.clone(),
            is_primary,
            position,
            verified_at: None,
            verification_token: None,
            verification_expires_at: None,
            verification_attempts: 0,
            meta: Some(data.stored_meta()),
            created_at: Some(time::now()),
            updated_at: None,
            deleted_at: None,
            __connection: laravel::model::__Connection::default(),
        }
    }

    /// The contacts of `kind` added to `owner` through the fake.
    fn added_for(&self, owner: &ModelRef, owner_id: OwnerKey, kind: &str) -> Vec<Contact> {
        self.state()
            .added
            .iter()
            .filter(|(_, _, contact)| {
                contact.owner_type.as_deref() == Some(owner.kind.as_str())
                    && contact.owner_id == Some(owner_id)
                    && contact.kind == kind
            })
            .map(|(_, _, contact)| contact.clone())
            .collect()
    }

    async fn stored(owner: &ModelRef, kind: &str) -> Result<Vec<Contact>> {
        ContactsManager.list(owner, Some(kind)).await
    }

    /// The position the item at the head of a sync would end up primary at.
    async fn synced_primary(owner: &ModelRef, kind: &str, items: &[ContactData]) -> Result<Option<usize>> {
        if let Some(flagged) = items.iter().rposition(|item| item.is_primary) {
            return Ok(Some(flagged));
        }
        let stored = Self::stored(owner, kind).await?;
        let primary = stored.iter().find(|contact| contact.is_primary);
        if let Some(primary) = primary
            && let Some(position) = items
                .iter()
                .position(|item| primary.value.as_deref() == Some(item.value.as_str()))
        {
            return Ok(Some(position));
        }
        let promotes = stored.is_empty() || primary.is_some();
        Ok((!items.is_empty() && promotes && ContactsConfig::current().auto_primary).then_some(0))
    }

    /// Every contact added through the fake, with its owner and data (as given), in order.
    pub fn added(&self) -> Vec<(ModelRef, ContactData, Contact)> {
        self.state().added.clone()
    }

    /// Asserts a contact was added.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_added(&self) {
        assert!(!self.state().added.is_empty(), "No contact was added.");
    }

    /// Asserts a contact passing `matching` (data, owner) was added.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_added_where(&self, matching: impl Fn(&ContactData, &ModelRef) -> bool) {
        let found = self.state().added.iter().any(|(owner, data, _)| matching(data, owner));
        assert!(found, "No matching contact was added.");
    }

    /// Asserts no contact was added.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_added(&self) {
        assert!(self.state().added.is_empty(), "A contact was added unexpectedly.");
    }

    /// Asserts contacts were synced, of `kind` when given.
    ///
    /// # Panics
    ///
    /// When none were.
    #[track_caller]
    pub fn assert_synced(&self, kind: Option<&str>) {
        self.assert_synced_where(kind, |_, _| true);
    }

    /// Asserts contacts were synced, of `kind` when given, with items passing `matching`
    /// (items, owner).
    ///
    /// # Panics
    ///
    /// When none were.
    #[track_caller]
    pub fn assert_synced_where(&self, kind: Option<&str>, matching: impl Fn(&[ContactData], &ModelRef) -> bool) {
        let kind = kind.map(kinds::kind_of);
        let found =
            self.state().synced.iter().any(|(owner, synced, items)| {
                kind.as_ref().is_none_or(|kind| kind == synced) && matching(items, owner)
            });
        assert!(found, "No matching contacts were synced.");
    }

    /// Asserts no contacts were synced.
    ///
    /// # Panics
    ///
    /// When some were.
    #[track_caller]
    pub fn assert_nothing_synced(&self) {
        assert!(self.state().synced.is_empty(), "Contacts were synced unexpectedly.");
    }

    /// Asserts a contact (`contact` when given) was updated.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_updated(&self, contact: Option<&Contact>) {
        self.assert_updated_where(contact, |_| true);
    }

    /// Asserts a contact (`contact` when given) was updated with data passing `matching`.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_updated_where(&self, contact: Option<&Contact>, matching: impl Fn(&ContactData) -> bool) {
        let found = self
            .state()
            .updated
            .iter()
            .any(|(updated, data)| contact.is_none_or(|contact| same(updated, contact)) && matching(data));
        assert!(found, "No matching contact was updated.");
    }

    /// Asserts no contact was updated.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_updated(&self) {
        assert!(self.state().updated.is_empty(), "A contact was updated unexpectedly.");
    }

    /// Asserts a contact (`contact` when given) was deleted.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_deleted(&self, contact: Option<&Contact>) {
        recorded(&self.state().deleted, contact, "No matching contact was deleted.");
    }

    /// Asserts no contact was deleted.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_deleted(&self) {
        assert!(self.state().deleted.is_empty(), "A contact was deleted unexpectedly.");
    }

    /// Asserts a contact (`contact` when given) was restored.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_restored(&self, contact: Option<&Contact>) {
        recorded(&self.state().restored, contact, "No matching contact was restored.");
    }

    /// Asserts a contact (`contact` when given) was deleted for good.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_force_deleted(&self, contact: Option<&Contact>) {
        recorded(
            &self.state().force_deleted,
            contact,
            "No matching contact was deleted for good.",
        );
    }

    /// Asserts a contact (`contact` when given) was set as primary.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_primary_set(&self, contact: Option<&Contact>) {
        recorded(
            &self.state().primary_set,
            contact,
            "No matching contact was set as primary.",
        );
    }

    /// Asserts no contact was set as primary.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_primary_set(&self) {
        assert!(
            self.state().primary_set.is_empty(),
            "A primary contact was set unexpectedly."
        );
    }

    /// Asserts a contact (`contact` when given) was marked verified.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_verified(&self, contact: Option<&Contact>) {
        recorded(
            &self.state().verified,
            contact,
            "No matching contact was marked verified.",
        );
    }

    /// Asserts no contact was marked verified.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_verified(&self) {
        assert!(
            self.state().verified.is_empty(),
            "A contact was marked verified unexpectedly."
        );
    }

    /// Asserts a verification of a contact (`contact` when given) was requested.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_verification_requested(&self, contact: Option<&Contact>) {
        recorded(
            &self.state().verification_requested,
            contact,
            "No matching contact verification was requested.",
        );
    }

    /// Asserts no verification was requested.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_no_verification_requested(&self) {
        assert!(
            self.state().verification_requested.is_empty(),
            "A contact verification was requested unexpectedly."
        );
    }

    /// Asserts a verification of a contact (`contact` when given) was confirmed.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_verification_confirmed(&self, contact: Option<&Contact>) {
        recorded(
            &self.state().verification_confirmed,
            contact,
            "No matching contact verification was confirmed.",
        );
    }

    /// Asserts no verification was confirmed.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_no_verification_confirmed(&self) {
        assert!(
            self.state().verification_confirmed.is_empty(),
            "A contact verification was confirmed unexpectedly."
        );
    }
}

#[async_trait]
impl ContactsApi for ContactsFake {
    async fn add(&self, owner: &ModelRef, data: ContactData) -> Result<Contact> {
        let prepared = support::prepare(data.clone())?;
        let owner_id = owner_key(owner)?;
        let pending = self.added_for(owner, owner_id, &prepared.kind);
        let stored = Self::stored(owner, &prepared.kind).await?;
        let first_of_kind = pending.is_empty() && stored.is_empty();
        let is_primary = prepared.is_primary || (first_of_kind && ContactsConfig::current().auto_primary);
        let position = prepared.position.unwrap_or_else(|| {
            pending
                .iter()
                .chain(&stored)
                .map(|contact| contact.position)
                .max()
                .map_or(0, |max| max + 1)
        });
        let contact = self.unsaved(owner, owner_id, &prepared, is_primary, position);
        self.state().added.push((owner.clone(), data, contact.clone()));
        Ok(contact)
    }

    async fn sync(&self, owner: &ModelRef, kind: &str, items: Vec<ContactData>) -> Result<Vec<Contact>> {
        let kind = kinds::kind_of(kind);
        let owner_id = owner_key(owner)?;
        let mut prepared = Vec::with_capacity(items.len());
        for (position, item) in (0_i64..).zip(items.iter().cloned()) {
            prepared.push(support::prepare_sync_item(item, &kind, position)?);
        }
        self.state().synced.push((owner.clone(), kind.clone(), items));
        let primary = Self::synced_primary(owner, &kind, &prepared).await?;
        Ok((0_i64..)
            .zip(&prepared)
            .enumerate()
            .map(|(index, (position, data))| self.unsaved(owner, owner_id, data, primary == Some(index), position))
            .collect())
    }

    async fn update(&self, contact: &Contact, data: ContactData) -> Result<Contact> {
        self.state().updated.push((contact.clone(), data));
        Ok(contact.clone())
    }

    async fn delete(&self, contact: &Contact) -> Result<()> {
        self.state().deleted.push(contact.clone());
        Ok(())
    }

    async fn restore(&self, contact: &Contact) -> Result<bool> {
        self.state().restored.push(contact.clone());
        Ok(contact.is_trashed())
    }

    async fn force_delete(&self, contact: &Contact) -> Result<()> {
        self.state().force_deleted.push(contact.clone());
        Ok(())
    }

    async fn set_primary(&self, contact: &Contact) -> Result<Contact> {
        self.state().primary_set.push(contact.clone());
        Ok(contact.clone())
    }

    async fn request_verification(&self, contact: &mut Contact) -> Result<VerificationToken> {
        self.state().verification_requested.push(contact.clone());
        Ok(VerificationToken::new(FAKE_TOKEN))
    }

    async fn confirm_verification(&self, contact: &Contact, _token: &str) -> Result<Contact> {
        self.state().verification_confirmed.push(contact.clone());
        Ok(contact.clone())
    }

    async fn mark_verified(&self, contact: &Contact, _at: Option<Timestamp>) -> Result<Contact> {
        self.state().verified.push(contact.clone());
        Ok(contact.clone())
    }

    async fn list(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Vec<Contact>> {
        ContactsManager.list(owner, kind).await
    }

    async fn primary(&self, owner: &ModelRef, kind: &str) -> Result<Option<Contact>> {
        ContactsManager.primary(owner, kind).await
    }

    async fn vcard(&self, owner: &ModelRef, name: &OwnerName) -> Result<String> {
        ContactsManager.vcard(owner, name).await
    }

    async fn relate(
        &self,
        contact: &Contact,
        other: &ModelRef,
        kind: &str,
        meta: Map<String, Value>,
    ) -> Result<Connection> {
        ContactsManager.relate(contact, other, kind, meta).await
    }

    async fn relations_of_kind(&self, contact: &Contact, kind: &str) -> Result<Vec<Contact>> {
        ContactsManager.relations_of_kind(contact, kind).await
    }

    async fn shared_with(&self, owner: &ModelRef) -> Result<Vec<Contact>> {
        ContactsManager.shared_with(owner).await
    }
}
