//! The package's input and output values: [`ContactData`] (the PHP `ContactData` DTO), the
//! [`VerificationToken`] a request hands out, and the [`OwnerName`] a vCard is headed with.

use std::fmt;

use addresses_for_rust_laravel::AddressData;
use serde_json::{Map, Value};

use crate::kinds::{self, ContactType, ValueRule};

/// One contact to add, sync or write over an existing one.
///
/// The kind is kept beside its [`ContactType`]: a registered custom kind (`whatsapp`) types as
/// [`ContactType::Custom`], while its label, icon and rules are keyed by the kind itself.
///
/// ```
/// use contacts_for_rust_laravel::{ContactData, ContactType};
///
/// let data = ContactData::email(" Jane@Example.com ").label("Work").primary(true);
/// assert_eq!(data.contact_type, ContactType::Email);
/// assert_eq!(data.kind, "email");
///
/// let chat = ContactData::of_kind("whatsapp", "+421900000000");
/// assert_eq!(chat.contact_type, ContactType::Custom);
/// assert_eq!(chat.kind, "whatsapp");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ContactData {
    /// The built-in type (PHP `type`).
    pub contact_type: ContactType,
    /// The raw kind stored in the `type` column.
    pub kind: String,
    /// The value, as given; the actions normalise it.
    pub value: String,
    /// A free-text label (`Work`, `Mobile`).
    pub label: Option<String>,
    /// The contact's display name; `None` leaves it (an add stores `""`).
    pub name: Option<String>,
    /// A category.
    pub category: Option<String>,
    /// Make it the owner's primary contact of its kind.
    pub is_primary: bool,
    /// Its position within the kind; `None` appends (an add) or leaves it (an update).
    pub position: Option<i64>,
    /// Free-form data.
    pub meta: Map<String, Value>,
    /// A structured address to attach (address kind only). A blank value is then filled with
    /// the address's single-line form.
    pub address: Option<AddressData>,
}

impl ContactData {
    /// A contact of a built-in type.
    pub fn new(kind: ContactType, value: impl Into<String>) -> Self {
        Self {
            contact_type: kind,
            kind: kind.as_str().to_owned(),
            value: value.into(),
            label: None,
            name: None,
            category: None,
            is_primary: false,
            position: None,
            meta: Map::new(),
            address: None,
        }
    }

    /// A contact of any kind: a built-in value types as itself, anything else as
    /// [`ContactType::Custom`] (blank is `custom`).
    pub fn of_kind(kind: impl AsRef<str>, value: impl Into<String>) -> Self {
        let kind = kinds::kind_of(kind);
        Self {
            contact_type: ContactType::from_value_or_custom(Some(&kind)),
            kind,
            ..Self::new(ContactType::Custom, value)
        }
    }

    /// An email address.
    pub fn email(value: impl Into<String>) -> Self {
        Self::new(ContactType::Email, value)
    }

    /// A phone number.
    pub fn phone(value: impl Into<String>) -> Self {
        Self::new(ContactType::Phone, value)
    }

    /// A URL.
    pub fn url(value: impl Into<String>) -> Self {
        Self::new(ContactType::Url, value)
    }

    /// An address, as one line.
    pub fn address(value: impl Into<String>) -> Self {
        Self::new(ContactType::Address, value)
    }

    /// An address from a structured one: the value is its single-line form.
    pub fn structured_address(address: AddressData) -> Self {
        Self::new(ContactType::Address, "").with_address(address)
    }

    /// With a label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// With a display name.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// With a category.
    #[must_use]
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    /// As the primary contact of its kind, or not.
    #[must_use]
    pub fn primary(mut self, is_primary: bool) -> Self {
        self.is_primary = is_primary;
        self
    }

    /// At a position within its kind.
    #[must_use]
    pub fn position(mut self, position: i64) -> Self {
        self.position = Some(position);
        self
    }

    /// With free-form data.
    #[must_use]
    pub fn meta(mut self, meta: Map<String, Value>) -> Self {
        self.meta = meta;
        self
    }

    /// With a structured address to attach.
    #[must_use]
    pub fn with_address(mut self, address: AddressData) -> Self {
        self.address = Some(address);
        self
    }

    /// The same contact with another value.
    #[must_use]
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// The same contact with its value normalised for its type.
    #[must_use]
    pub fn normalized(self) -> Self {
        let value = self.contact_type.normalize(&self.value);
        self.with_value(value)
    }

    /// The kind's label.
    pub fn kind_label(&self) -> String {
        kinds::label(&self.kind)
    }

    /// The kind's icon.
    pub fn kind_icon(&self) -> String {
        kinds::icon(&self.kind)
    }

    /// The rules the value passes.
    pub fn rules(&self) -> Vec<ValueRule> {
        kinds::rules(&self.kind)
    }

    /// The meta as stored: `[]` when empty, as the PHP collection cast writes it.
    pub(crate) fn stored_meta(&self) -> Value {
        if self.meta.is_empty() {
            Value::Array(Vec::new())
        } else {
            Value::Object(self.meta.clone())
        }
    }
}

/// A plain verification code or token, as handed out once. Its `Debug` is redacted and it has
/// no `Display` or `Serialize`, so it can't reach a log line or a response by accident; read it
/// with [`expose`](Self::expose) to deliver it.
#[derive(Clone, PartialEq, Eq)]
pub struct VerificationToken(String);

impl VerificationToken {
    /// Wraps a plain token.
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The plain token, to deliver.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for VerificationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("VerificationToken([redacted])")
    }
}

/// The owner's name a vCard is headed with: the full name, the structured parts, or both. A
/// package can't read host columns, so the host passes them (the PHP twin reads `name`,
/// `last_name`/`family_name`/`surname`, `first_name`/`given_name`, …).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerName {
    /// The display name (`FN`).
    pub full: Option<String>,
    /// The family name.
    pub family: Option<String>,
    /// The given name.
    pub given: Option<String>,
    /// Additional (middle) names.
    pub additional: Option<String>,
    /// A prefix (`Dr.`).
    pub prefix: Option<String>,
    /// A suffix (`PhD`).
    pub suffix: Option<String>,
}

impl OwnerName {
    /// No name: the card reads `Contact`.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// A full name.
    pub fn full(name: impl Into<String>) -> Self {
        Self {
            full: Some(name.into()),
            ..Self::default()
        }
    }

    /// A given and a family name.
    pub fn parts(given: impl Into<String>, family: impl Into<String>) -> Self {
        Self {
            given: Some(given.into()),
            family: Some(family.into()),
            ..Self::default()
        }
    }

    /// With additional (middle) names.
    #[must_use]
    pub fn additional(mut self, additional: impl Into<String>) -> Self {
        self.additional = Some(additional.into());
        self
    }

    /// With a prefix.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// With a suffix.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }
}
