//! One owner's contact book and its fluent builder.

use addresses_for_rust_laravel::AddressData;
use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
use serde_json::{Map, Value};

use crate::data::{ContactData, OwnerName};
use crate::error::{ContactsError, Result};
use crate::kinds::{self, ContactType};
use crate::models::Contact;

/// One owner's contacts (PHP `Contacts::for($owner)`). Every method goes through
/// [`contacts()`](crate::contacts), so a test's fake sees it.
///
/// ```ignore
/// let book = contacts_of(&company);
/// book.email("office@acme.test").label("Work").primary(true).add().await?;
/// let email = book.primary(ContactType::Email).await?;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactBook {
    owner: ModelRef,
}

/// The contact book of a host model.
pub fn contacts_of<M>(model: &M) -> ContactBook
where
    M: Model,
    M::Key: Into<RefKey>,
{
    ContactBook::new(ModelRef::of(model))
}

impl ContactBook {
    /// The book of `owner`.
    pub fn new(owner: ModelRef) -> Self {
        Self { owner }
    }

    /// The owner.
    pub fn owner(&self) -> &ModelRef {
        &self.owner
    }

    /// Starts an email contact; [`PendingContact::add`] adds it.
    pub fn email(&self, value: impl Into<String>) -> PendingContact {
        self.pending().typed(ContactType::Email, None).value(value)
    }

    /// Starts a phone contact.
    pub fn phone(&self, value: impl Into<String>) -> PendingContact {
        self.pending().typed(ContactType::Phone, None).value(value)
    }

    /// Starts a URL contact.
    pub fn url(&self, value: impl Into<String>) -> PendingContact {
        self.pending().typed(ContactType::Url, None).value(value)
    }

    /// Starts a one-line address contact.
    pub fn address(&self, value: impl Into<String>) -> PendingContact {
        self.pending().typed(ContactType::Address, None).value(value)
    }

    /// Starts an address contact from a structured address.
    pub fn structured_address(&self, address: AddressData) -> PendingContact {
        self.pending().structured_address(address)
    }

    /// Starts a contact of any kind (a [`ContactType`] value or a registered custom kind).
    pub fn kind(&self, kind: impl AsRef<str>) -> PendingContact {
        self.pending().kind(kind)
    }

    fn pending(&self) -> PendingContact {
        PendingContact::new(self.clone())
    }

    /// Adds a contact.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::add`](crate::ContactsApi::add).
    pub async fn add(&self, data: ContactData) -> Result<Contact> {
        crate::contacts().await?.add(&self.owner, data).await
    }

    /// Makes the contacts of `kind` exactly `items`, in order.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::sync`](crate::ContactsApi::sync).
    pub async fn sync(&self, kind: impl AsRef<str>, items: Vec<ContactData>) -> Result<Vec<Contact>> {
        crate::contacts().await?.sync(&self.owner, kind.as_ref(), items).await
    }

    /// Writes `data` over one of this owner's contacts.
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotOwned`] when it belongs to another owner, and as
    /// [`ContactsApi::update`](crate::ContactsApi::update).
    pub async fn update(&self, contact: &Contact, data: ContactData) -> Result<Contact> {
        self.owned(contact).await?;
        crate::contacts().await?.update(contact, data).await
    }

    /// Trashes one of this owner's contacts.
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotOwned`] when it belongs to another owner.
    pub async fn delete(&self, contact: &Contact) -> Result<()> {
        self.owned(contact).await?;
        crate::contacts().await?.delete(contact).await
    }

    /// Makes one of this owner's contacts the primary of its kind.
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotOwned`] when it belongs to another owner, and as
    /// [`ContactsApi::set_primary`](crate::ContactsApi::set_primary).
    pub async fn set_primary(&self, contact: &Contact) -> Result<Contact> {
        self.owned(contact).await?;
        crate::contacts().await?.set_primary(contact).await
    }

    /// Every live contact, by position then key.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn all(&self) -> Result<Vec<Contact>> {
        crate::contacts().await?.list(&self.owner, None).await
    }

    /// The live contacts of `kind`, by position then key.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn of_type(&self, kind: impl AsRef<str>) -> Result<Vec<Contact>> {
        crate::contacts().await?.list(&self.owner, Some(kind.as_ref())).await
    }

    /// The primary contact of `kind`.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn primary(&self, kind: impl AsRef<str>) -> Result<Option<Contact>> {
        crate::contacts().await?.primary(&self.owner, kind.as_ref()).await
    }

    /// The contacts as one vCard 3.0, headed with `name`.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn vcard(&self, name: &OwnerName) -> Result<String> {
        crate::contacts().await?.vcard(&self.owner, name).await
    }

    /// Refuses a contact of another owner: the caller's copy and, when it is stored, the stored
    /// row (a stale or hand-built `Contact` can't name this owner and key another owner's row).
    async fn owned(&self, contact: &Contact) -> Result<()> {
        if !contact.is_owned_by(&self.owner) {
            return Err(ContactsError::NotOwned);
        }
        match crate::actions::group::read(contact.id, false).await? {
            Some(stored) if !stored.is_owned_by(&self.owner) => Err(ContactsError::NotOwned),
            _ => Ok(()),
        }
    }
}

/// A fluent contact for one owner (PHP `PendingContact`), started from a [`ContactBook`].
#[derive(Debug, Clone, PartialEq)]
pub struct PendingContact {
    book: ContactBook,
    data: ContactData,
    typed: bool,
}

impl PendingContact {
    fn new(book: ContactBook) -> Self {
        Self {
            book,
            data: ContactData::new(ContactType::Custom, ""),
            typed: false,
        }
    }

    fn typed(mut self, kind_type: ContactType, kind: Option<String>) -> Self {
        self.data.contact_type = kind_type;
        self.data.kind = kind.unwrap_or_else(|| kind_type.as_str().to_owned());
        self.typed = true;
        self
    }

    /// The kind: a [`ContactType`] value or a registered custom kind.
    #[must_use]
    pub fn kind(self, kind: impl AsRef<str>) -> Self {
        let kind = kinds::kind_of(kind);
        self.typed(ContactType::from_value_or_custom(Some(&kind)), Some(kind))
    }

    /// The value.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.data.value = value.into();
        self
    }

    /// A structured address to attach; untyped, the contact becomes an address.
    #[must_use]
    pub fn structured_address(mut self, address: AddressData) -> Self {
        self.data.address = Some(address);
        if !self.typed {
            self = self.typed(ContactType::Address, None);
            self.typed = false;
        }
        self
    }

    /// A free-text label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.data.label = Some(label.into());
        self
    }

    /// A display name.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.data.name = Some(name.into());
        self
    }

    /// A category.
    #[must_use]
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.data.category = Some(category.into());
        self
    }

    /// Makes it the primary contact of its kind, or not.
    #[must_use]
    pub fn primary(mut self, primary: bool) -> Self {
        self.data.is_primary = primary;
        self
    }

    /// Free-form data.
    #[must_use]
    pub fn meta(mut self, meta: Map<String, Value>) -> Self {
        self.data.meta = meta;
        self
    }

    /// The data it would add.
    pub fn data(&self) -> &ContactData {
        &self.data
    }

    /// Adds it.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::add`](crate::ContactsApi::add).
    pub async fn add(self) -> Result<Contact> {
        self.book.add(self.data).await
    }
}
