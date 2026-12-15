//! The `contacts` row: one email, phone, URL, address or other contact of an owner.

use addresses_for_rust_laravel::HasAddresses;
use connections_for_rust_laravel::HasConnections;
use laravel::db::Builder;
use laravel::hash::PasswordHash;
use laravel::model::{Changes, Faker, Hooks, IntoCreate, Model, create, factory, model};
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use serde_json::{Map, Value};

use crate::actions::support;
use crate::data::VerificationToken;
use crate::error::{ContactsError, Result};
use crate::keys::{self as owner_keys, OwnerKey};
use crate::kinds::{self, ContactType};

/// One contact of an owner (any host model, or none), by kind.
///
/// Deleting a contact through the package (`contacts().delete()`, [`ContactBook::delete`](crate::ContactBook::delete))
/// trashes it: `deleted_at` is set and the row stays, holding no primary slot, and its
/// structured addresses and relationship edges are trashed with it. Every read of the package
/// skips trashed rows. The model's own `delete()` is the framework's permanent delete, the same
/// as `contacts().force_delete()`: the row goes, its addresses and relationship edges with it,
/// and no other contact is promoted. Laravel Rust has no global scopes, so the model's generated
/// `query()`, `find()` and `all()` can't: they read the whole table, like PHP's
/// `Contact::withTrashed()`. Start your own queries from [`Contact::not_trashed()`] (PHP's
/// `Contact::query()`), [`Contact::only_trashed()`] or [`Contact::with_trashed()`].
///
/// The verification token is stored as a bcrypt hash and never serialised.
#[model(table = "contacts", hooks)]
pub struct Contact {
    /// The key.
    pub id: i64,
    /// The owner's morph name; `None` for an owner-less contact.
    pub owner_type: Option<String>,
    /// The owner's key; `None` for an owner-less contact. An integer by default; a UUID or ULID
    /// with the `uuid-keys` / `ulid-keys` feature ([`crate::keys`]).
    pub owner_id: Option<OwnerKey>,
    /// The raw kind (the `type` column): a [`ContactType`] value or a registered custom kind.
    #[default]
    #[column("type")]
    #[serde(rename = "type")]
    pub kind: String,
    /// The display name.
    pub name: String,
    /// The value, normalised for its kind.
    pub value: Option<String>,
    /// A free-text label.
    pub label: Option<String>,
    /// A category.
    pub category: Option<String>,
    /// Whether it is the owner's primary contact of its kind.
    #[default]
    pub is_primary: bool,
    /// Its position within the kind.
    #[default]
    pub position: i64,
    /// When the value was verified.
    pub verified_at: Option<Timestamp>,
    /// The pending token's bcrypt hash.
    #[serde(skip)]
    pub verification_token: Option<PasswordHash>,
    /// When the pending token expires.
    pub verification_expires_at: Option<Timestamp>,
    /// Wrong guesses spent on the pending token.
    #[default]
    pub verification_attempts: i64,
    /// Free-form data.
    pub meta: Option<Value>,
    /// When it was created.
    pub created_at: Option<Timestamp>,
    /// When it was last changed.
    pub updated_at: Option<Timestamp>,
    /// When it was trashed.
    pub deleted_at: Option<Timestamp>,
}

impl Hooks for Contact {
    // A verification proves ownership of ONE value of ONE kind. Changing either drops it and
    // voids the pending token, so a verified address can't be swapped for another and stay
    // verified, and a token sent to the old value can't confirm the new one. A write that sets
    // the verification fields itself (an import) is taken at its word. Bulk query writes skip
    // hooks, as Eloquent's mass updates skip model events.
    fn updating(&mut self, changes: &Changes<Self>) -> impl Future<Output = laravel::Result<()>> + Send {
        if changes.has(Self::value) || changes.has(Self::kind) {
            if !changes.has(Self::verified_at) {
                self.verified_at = None;
            }
            if !changes.has(Self::verification_token) {
                self.verification_token = None;
                self.verification_expires_at = None;
                self.verification_attempts = 0;
            }
        }
        std::future::ready(Ok(()))
    }

    // The framework's `delete()` removes the row for good: the contact's structured addresses
    // and relationship edges go with it (as PHP's `forceDelete()` cascades), never left behind
    // pointing at a missing contact.
    async fn deleting(&self) -> laravel::Result<()> {
        support::force_delete_dependents(self)
            .await
            .map_err(ContactsError::into_framework)?;
        support::flush_connection_cache()
            .await
            .map_err(ContactsError::into_framework)
    }
}

impl HasAddresses for Contact {}

impl HasConnections for Contact {}

impl Contact {
    /// Live (not trashed) contacts: PHP's default `Contact::query()`.
    pub fn not_trashed() -> Builder<Self> {
        Self::query().filter(Self::deleted_at.is_null())
    }

    /// Trashed contacts only (PHP's `onlyTrashed()`).
    pub fn only_trashed() -> Builder<Self> {
        Self::query().filter(Self::deleted_at.is_not_null())
    }

    /// Every contact, trashed or not (PHP's `withTrashed()`); the same as `query()`.
    pub fn with_trashed() -> Builder<Self> {
        Self::query()
    }

    /// The live contacts of `owner`, by position then key (PHP's `forOwner()->ordered()`).
    ///
    /// # Errors
    ///
    /// [`ContactsError::UnsupportedKey`](crate::ContactsError::UnsupportedKey) when the owner's key
    /// isn't a canonical key of this build's type ([`crate::keys::parse`]).
    pub fn of_owner(owner: &ModelRef) -> Result<Builder<Self>> {
        let id = owner_key(owner)?;
        Ok(Self::not_trashed()
            .filter(Self::owner_type.eq(owner.kind.as_str()))
            .filter(Self::owner_id.eq(id))
            .order_by(Self::position)
            .order_by(Self::id))
    }

    /// The owner, as a morph name and key; `None` for an owner-less contact.
    pub fn owner(&self) -> Option<ModelRef> {
        match (&self.owner_type, &self.owner_id) {
            (Some(kind), Some(id)) => Some(ModelRef::new(kind.clone(), *id)),
            _ => None,
        }
    }

    /// Whether it belongs to `owner`. The key must be canonical ([`crate::keys::parse`]): `5` and
    /// `"5"` name the same owner, `"05"` none, as PHP compares the keys as strings.
    pub fn is_owned_by(&self, owner: &ModelRef) -> bool {
        self.owner_type.as_deref() == Some(owner.kind.as_str())
            && self.owner_id.is_some()
            && parse_key(owner) == self.owner_id
    }

    /// Whether it was trashed.
    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Whether its value was verified.
    pub fn is_verified(&self) -> bool {
        self.verified_at.is_some()
    }

    /// Whether a verification is pending (a token, not yet verified).
    pub fn is_pending_verification(&self) -> bool {
        self.verified_at.is_none() && self.verification_token.is_some()
    }

    /// The built-in type: the kind's own, or [`ContactType::Custom`] for a custom kind.
    pub fn contact_type(&self) -> ContactType {
        ContactType::from_value_or_custom(Some(self.kind_key()))
    }

    /// The raw kind; blank reads as `custom`.
    pub fn kind_key(&self) -> &str {
        if self.kind.is_empty() {
            ContactType::Custom.as_str()
        } else {
            &self.kind
        }
    }

    /// The kind's label: configured, translated, or the kind with its first letter upper-cased.
    pub fn kind_label(&self) -> String {
        kinds::label(self.kind_key())
    }

    /// The kind's icon.
    pub fn kind_icon(&self) -> String {
        kinds::icon(self.kind_key())
    }

    /// The meta as a map (`[]`, as PHP stores an empty one, reads as empty).
    pub fn meta_map(&self) -> Map<String, Value> {
        match &self.meta {
            Some(Value::Object(map)) => map.clone(),
            _ => Map::new(),
        }
    }

    /// This contact as a reference (`contact` + key).
    pub fn reference(&self) -> ModelRef {
        ModelRef::new(Self::META.morph, self.id)
    }

    /// The single-line form of its primary structured address, else its value.
    ///
    /// # Errors
    ///
    /// When the addresses can't be read.
    pub async fn formatted_address(&self) -> Result<Option<String>> {
        if let Some(address) = self.primary_address().await? {
            let formatted = address.formatted(", ");
            if !formatted.is_empty() {
                return Ok(Some(formatted));
            }
        }
        Ok(self.value.clone())
    }

    /// This contact as a vCard 3.0.
    pub fn to_vcard(&self) -> String {
        crate::vcard::for_contacts(std::slice::from_ref(self), None)
    }

    /// Starts a verification of the value (through [`contacts()`](crate::contacts)) and
    /// refreshes this copy to the stored row, holding the new hash, as PHP does.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::request_verification`](crate::ContactsApi::request_verification).
    pub async fn request_verification(&mut self) -> Result<VerificationToken> {
        crate::contacts().await?.request_verification(self).await
    }

    /// Confirms the pending verification with `token` (through [`contacts()`](crate::contacts)).
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::confirm_verification`](crate::ContactsApi::confirm_verification).
    pub async fn confirm_verification(&self, token: &str) -> Result<Self> {
        crate::contacts().await?.confirm_verification(self, token).await
    }

    /// Relates this contact to `other` under `kind` (`works_at`, `spouse_of`), stored as a
    /// connection with `kind` in its meta (through [`contacts()`](crate::contacts)).
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::relate`](crate::ContactsApi::relate).
    pub async fn relate_to(
        &self,
        other: &ModelRef,
        kind: &str,
        meta: Map<String, Value>,
    ) -> Result<connections_for_rust_laravel::Connection> {
        crate::contacts().await?.relate(self, other, kind, meta).await
    }

    /// The live contacts this one is related to under `kind`.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::relations_of_kind`](crate::ContactsApi::relations_of_kind).
    pub async fn relations_of_kind(&self, kind: &str) -> Result<Vec<Self>> {
        crate::contacts().await?.relations_of_kind(self, kind).await
    }
}

/// The owner's key as the `owner_id` column stores it, when it is canonical.
pub(crate) fn parse_key(owner: &ModelRef) -> Option<OwnerKey> {
    owner_keys::parse(owner)
}

/// The owner's key, or [`ContactsError::UnsupportedKey`](crate::ContactsError::UnsupportedKey).
pub(crate) fn owner_key(owner: &ModelRef) -> Result<OwnerKey> {
    parse_key(owner).ok_or_else(|| crate::ContactsError::UnsupportedKey(format!("{} #{}", owner.kind, owner.id)))
}

/// Builds contact rows: a plain owner-less `custom` contact unless a state says otherwise.
#[factory(Contact)]
pub struct ContactFactory;

impl ContactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Contact> {
        let label = fake.boolean(50).then(|| fake.word());
        let category = fake.boolean(50).then(|| fake.word());
        create!(Contact {
            kind: ContactType::Custom.as_str(),
            name: fake.name(),
            value: Some(fake.word()),
            label: label,
            category: category,
            is_primary: false,
            position: 0_i64,
            verified_at: None::<Timestamp>,
        })
    }

    /// Owned by `owner`.
    #[must_use]
    pub fn for_owner(self, owner: &ModelRef) -> Self {
        let kind = owner.kind.clone();
        let id = parse_key(owner);
        self.state(move |contact, _| contact.owner_type(Some(kind.clone())).owner_id(id))
    }

    /// Of a kind (a [`ContactType`] or a custom kind name).
    #[must_use]
    pub fn of_type(self, kind: impl AsRef<str>) -> Self {
        let kind = kinds::kind_of(kind);
        self.state(move |contact, _| contact.kind(&kind))
    }

    /// An email address.
    #[must_use]
    pub fn email(self) -> Self {
        self.state(|contact, fake| contact.kind("email").value(Some(fake.email())))
    }

    /// A phone number in international form.
    #[must_use]
    pub fn phone(self) -> Self {
        self.state(|contact, fake| {
            let number = format!("+{}{:09}", fake.number(1_u8..=9), fake.number(0_u32..=999_999_999));
            contact.kind("phone").value(Some(number))
        })
    }

    /// A URL.
    #[must_use]
    pub fn url(self) -> Self {
        self.state(|contact, fake| contact.kind("url").value(Some(fake.url())))
    }

    /// A one-line address.
    #[must_use]
    pub fn address(self) -> Self {
        self.state(|contact, fake| {
            let line = format!("{}, {} {}", fake.street_address(), fake.postal_code(), fake.city());
            contact.kind("address").value(Some(line))
        })
    }

    /// The primary contact of its kind.
    #[must_use]
    pub fn primary(self) -> Self {
        self.state(|contact, _| contact.is_primary(true))
    }

    /// Verified now, with no pending token.
    #[must_use]
    pub fn verified(self) -> Self {
        self.state(|contact, _| {
            contact
                .verified_at(Some(crate::time::now()))
                .verification_token(None::<PasswordHash>)
                .verification_expires_at(None::<Timestamp>)
        })
    }

    /// A pending verification for the code `123456`, expiring in an hour.
    #[must_use]
    pub fn pending_verification(self) -> Self {
        self.state(|contact, _| {
            contact
                .verified_at(None::<Timestamp>)
                .verification_token("123456".to_owned())
                .verification_expires_at(Some(crate::time::minutes_from_now(60)))
        })
    }
}

/// Query conditions for [`Contact::query()`] (the PHP scopes).
pub mod scopes {
    use laravel::db::Condition;
    use package_toolkit_for_rust_laravel::reference::ModelRef;

    use super::{Contact, parse_key};
    use crate::normalize::php_trim;

    /// Owned by `owner`, or also owner-less ones (PHP `forOwner($owner, true)`).
    pub fn for_owner(owner: &ModelRef, also_without_owner: bool) -> Condition {
        let of_type = Contact::owner_type.eq(owner.kind.as_str());
        // A key the column can't hold names no stored owner.
        let of_owner = match parse_key(owner) {
            Some(id) => of_type & Contact::owner_id.eq(id),
            None => of_type & Contact::owner_id.is_null() & Contact::owner_id.is_not_null(),
        };
        if also_without_owner {
            of_owner | without_owner()
        } else {
            of_owner
        }
    }

    /// Owner-less.
    pub fn without_owner() -> Condition {
        Contact::owner_id.is_null() & Contact::owner_type.is_null()
    }

    /// In a category.
    pub fn for_category(category: &str) -> Condition {
        Contact::category.eq(category)
    }

    /// Without a category.
    pub fn without_category() -> Condition {
        Contact::category.is_null()
    }

    /// Of a kind (a [`ContactType`](crate::ContactType) or a custom kind name).
    pub fn of_type(kind: impl AsRef<str>) -> Condition {
        Contact::kind.eq(kind.as_ref())
    }

    /// Primary contacts.
    pub fn primary() -> Condition {
        Contact::is_primary.eq(true)
    }

    /// Verified (`true`) or unverified (`false`) contacts.
    pub fn verified(verified: bool) -> Condition {
        if verified {
            Contact::verified_at.is_not_null()
        } else {
            Contact::verified_at.is_null()
        }
    }

    /// Unverified, with a pending token.
    pub fn pending_verification() -> Condition {
        Contact::verified_at.is_null() & Contact::verification_token.is_not_null()
    }

    /// Name, value or label containing `term` (trimmed; `%`, `_` and `\` match themselves).
    /// A blank term matches everything. Case-insensitive on PostgreSQL too.
    pub fn search(term: &str) -> Condition {
        let term = php_trim(term);
        if term.is_empty() {
            return Contact::id.ge(i64::MIN);
        }
        let pattern = format!("%{}%", escape_like(term));
        let escape = "\\";
        Contact::name
            .expr()
            .like(laravel::db::raw!("{pattern} escape {escape}"))
            | Contact::value
                .expr()
                .like(laravel::db::raw!("{pattern} escape {escape}"))
            | Contact::label
                .expr()
                .like(laravel::db::raw!("{pattern} escape {escape}"))
    }

    fn escape_like(term: &str) -> String {
        let mut escaped = String::with_capacity(term.len());
        for c in term.chars() {
            if matches!(c, '\\' | '%' | '_') {
                escaped.push('\\');
            }
            escaped.push(c);
        }
        escaped
    }
}
