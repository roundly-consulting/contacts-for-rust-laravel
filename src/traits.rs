//! The host-model traits.

use addresses_for_rust_laravel::AddressData;
use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};

use crate::book::ContactBook;
use crate::data::{ContactData, OwnerName};
use crate::error::Result;
use crate::kinds::ContactType;
use crate::models::Contact;

/// Gives a host model a contact book (PHP `HasContacts`). Every method goes through
/// [`contacts()`](crate::contacts), so a test's fake sees each call.
///
/// ```ignore
/// impl HasContacts for Company {}
///
/// company.add_email("office@acme.test", Some("Work"), true).await?;
/// let email = company.primary_email().await?;
/// ```
pub trait HasContacts: Model + Send + Sync
where
    Self::Key: Into<RefKey>,
{
    /// This model as a contact owner: its morph name and key.
    fn contact_owner(&self) -> ModelRef {
        ModelRef::of(self)
    }

    /// This model's contact book.
    fn contact_book(&self) -> ContactBook {
        ContactBook::new(self.contact_owner())
    }

    /// Adds a contact.
    fn add_contact(&self, data: ContactData) -> impl Future<Output = Result<Contact>> + Send {
        let book = self.contact_book();
        async move { book.add(data).await }
    }

    /// Adds an email address.
    fn add_email(
        &self,
        value: impl Into<String>,
        label: Option<&str>,
        primary: bool,
    ) -> impl Future<Output = Result<Contact>> + Send {
        self.add_contact(labelled(ContactData::email(value), label, primary))
    }

    /// Adds a phone number.
    fn add_phone(
        &self,
        value: impl Into<String>,
        label: Option<&str>,
        primary: bool,
    ) -> impl Future<Output = Result<Contact>> + Send {
        self.add_contact(labelled(ContactData::phone(value), label, primary))
    }

    /// Adds a URL.
    fn add_url(
        &self,
        value: impl Into<String>,
        label: Option<&str>,
        primary: bool,
    ) -> impl Future<Output = Result<Contact>> + Send {
        self.add_contact(labelled(ContactData::url(value), label, primary))
    }

    /// Adds a one-line address (PHP `addAddressContact()`; the `addAddress()` alias is left
    /// out, as it would clash with `HasAddresses::add_address` on a model with both traits).
    fn add_address_contact(
        &self,
        value: impl Into<String>,
        label: Option<&str>,
        primary: bool,
    ) -> impl Future<Output = Result<Contact>> + Send {
        self.add_contact(labelled(ContactData::address(value), label, primary))
    }

    /// Adds an address from a structured one.
    fn add_structured_address(
        &self,
        address: AddressData,
        label: Option<&str>,
        primary: bool,
    ) -> impl Future<Output = Result<Contact>> + Send {
        self.add_contact(labelled(ContactData::structured_address(address), label, primary))
    }

    /// Every live contact, by position then key (PHP's `contacts` relation).
    fn all_contacts(&self) -> impl Future<Output = Result<Vec<Contact>>> + Send {
        let book = self.contact_book();
        async move { book.all().await }
    }

    /// The live contacts of `kind`.
    fn contacts_of_type(&self, kind: impl AsRef<str>) -> impl Future<Output = Result<Vec<Contact>>> + Send {
        let book = self.contact_book();
        let kind = kind.as_ref().to_owned();
        async move { book.of_type(kind).await }
    }

    /// The primary contact of `kind`.
    fn primary_contact(&self, kind: impl AsRef<str>) -> impl Future<Output = Result<Option<Contact>>> + Send {
        let book = self.contact_book();
        let kind = kind.as_ref().to_owned();
        async move { book.primary(kind).await }
    }

    /// The primary email address.
    fn primary_email(&self) -> impl Future<Output = Result<Option<Contact>>> + Send {
        self.primary_contact(ContactType::Email)
    }

    /// The primary phone number.
    fn primary_phone(&self) -> impl Future<Output = Result<Option<Contact>>> + Send {
        self.primary_contact(ContactType::Phone)
    }

    /// The contacts as one vCard 3.0, headed with `name` (PHP reads the name from the model's
    /// columns; pass them here).
    fn contacts_vcard(&self, name: &OwnerName) -> impl Future<Output = Result<String>> + Send {
        let book = self.contact_book();
        let name = name.clone();
        async move { book.vcard(&name).await }
    }
}

fn labelled(data: ContactData, label: Option<&str>, primary: bool) -> ContactData {
    let data = data.primary(primary);
    match label {
        Some(label) => data.label(label),
        None => data,
    }
}

/// Notification routes read from the owner's primary contacts (PHP
/// `RoutesNotificationsViaContacts`): mail to the primary email, SMS (Vonage, Twilio) to the
/// primary phone; `None` without one. Laravel Rust's `Receives::route` can't query, so read
/// the route before sending and return it from there.
pub trait RoutesNotificationsViaContacts: HasContacts
where
    Self::Key: Into<RefKey>,
{
    /// The primary email's value.
    fn route_notification_for_mail(&self) -> impl Future<Output = Result<Option<String>>> + Send {
        route(self.primary_email())
    }

    /// The primary phone's value (Vonage).
    fn route_notification_for_vonage(&self) -> impl Future<Output = Result<Option<String>>> + Send {
        route(self.primary_phone())
    }

    /// The primary phone's value (Twilio).
    fn route_notification_for_twilio(&self) -> impl Future<Output = Result<Option<String>>> + Send {
        route(self.primary_phone())
    }
}

async fn route(primary: impl Future<Output = Result<Option<Contact>>> + Send) -> Result<Option<String>> {
    Ok(primary
        .await?
        .and_then(|contact| contact.value)
        .filter(|value| !value.is_empty()))
}
