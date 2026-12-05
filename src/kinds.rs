//! Contact kinds: the six built-in [`ContactType`]s, the registry of custom kinds and
//! overrides, and their labels, icons and validation rules (the PHP twin's `ContactType` enum,
//! `ContactKind` and the `contacts.types` config).

use std::fmt;
use std::sync::Arc;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config::ContactsConfig;
use crate::error::ContactsError;
use crate::normalize;
use package_toolkit_for_rust_laravel::translation;

/// The built-in kind a contact types as. A kind outside the six (`whatsapp`) types as
/// [`Custom`](Self::Custom), while the contact keeps the raw kind for its label, icon and rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContactType {
    /// `email`.
    Email,
    /// `phone`.
    Phone,
    /// `address`.
    Address,
    /// `url`.
    Url,
    /// `social`.
    Social,
    /// `custom`: anything else.
    Custom,
}

impl ContactType {
    /// Every type, in declaration order.
    pub const ALL: [Self; 6] = [
        Self::Email,
        Self::Phone,
        Self::Address,
        Self::Url,
        Self::Social,
        Self::Custom,
    ];

    /// The stored value (`email`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Phone => "phone",
            Self::Address => "address",
            Self::Url => "url",
            Self::Social => "social",
            Self::Custom => "custom",
        }
    }

    /// The type of a stored kind: a built-in value, else [`Custom`](Self::Custom).
    pub fn from_value_or_custom(value: Option<&str>) -> Self {
        value
            .and_then(|value| Self::ALL.into_iter().find(|kind| kind.as_str() == value))
            .unwrap_or(Self::Custom)
    }

    /// The stored values, in order.
    pub fn values() -> Vec<&'static str> {
        Self::ALL.iter().map(|kind| kind.as_str()).collect()
    }

    /// `(value, label)` pairs, for a select.
    pub fn options() -> Vec<(&'static str, String)> {
        Self::ALL.iter().map(|kind| (kind.as_str(), kind.label())).collect()
    }

    /// The label: configured, else translated (`contacts::types.<value>`), else the value with
    /// its first letter upper-cased.
    pub fn label(self) -> String {
        let config = ContactsConfig::current();
        if let Some(label) = config.types.get(self.as_str()).and_then(KindDefinition::label_override) {
            return label.to_owned();
        }
        let key = format!("{}::types.{}", crate::NAMESPACE, self.as_str());
        let translated = translation::trans(&key);
        if translated != key {
            return translated;
        }
        ucfirst(self.as_str())
    }

    /// The icon name: configured, else the built-in one (`envelope`, `phone`, `map-pin`,
    /// `globe-alt`, `at-symbol`, `identification`).
    pub fn icon(self) -> String {
        let config = ContactsConfig::current();
        if let Some(icon) = config.types.get(self.as_str()).and_then(KindDefinition::icon_override) {
            return icon.to_owned();
        }
        match self {
            Self::Email => "envelope",
            Self::Phone => "phone",
            Self::Address => "map-pin",
            Self::Url => "globe-alt",
            Self::Social => "at-symbol",
            Self::Custom => "identification",
        }
        .to_owned()
    }

    /// The rules a value of this type passes: configured, else the built-in ones.
    pub fn rules(self) -> Vec<ValueRule> {
        let config = ContactsConfig::current();
        rules_in(&config.types, self, self.as_str())
    }

    /// `value` normalised for this type (see [`crate::normalize`]).
    pub fn normalize(self, value: &str) -> String {
        normalize::normalize(self, value)
    }
}

impl AsRef<str> for ContactType {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for ContactType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<ContactType> for String {
    fn from(kind: ContactType) -> Self {
        kind.as_str().to_owned()
    }
}

/// The raw kind of a type or a kind name; blank is `custom` (the PHP `ContactKind::of`).
pub fn kind_of(kind: impl AsRef<str>) -> String {
    let kind = kind.as_ref();
    if kind.is_empty() {
        ContactType::Custom.as_str().to_owned()
    } else {
        kind.to_owned()
    }
}

/// A kind's label: the kind's configured label, else its type's [`label`](ContactType::label).
pub fn label(kind: &str) -> String {
    let config = ContactsConfig::current();
    if let Some(label) = config.types.get(kind).and_then(KindDefinition::label_override) {
        return label.to_owned();
    }
    ContactType::from_value_or_custom(Some(kind)).label()
}

/// A kind's icon: the kind's configured icon, else its type's [`icon`](ContactType::icon).
pub fn icon(kind: &str) -> String {
    let config = ContactsConfig::current();
    if let Some(icon) = config.types.get(kind).and_then(KindDefinition::icon_override) {
        return icon.to_owned();
    }
    ContactType::from_value_or_custom(Some(kind)).icon()
}

/// The rules a value of `kind` passes: the kind's configured rules, else its type's.
pub fn rules(kind: &str) -> Vec<ValueRule> {
    let config = ContactsConfig::current();
    rules_in(&config.types, ContactType::from_value_or_custom(Some(kind)), kind)
}

/// Every kind a contact may be added under: the six built-in values, then the registered ones.
pub fn kinds() -> Vec<String> {
    let config = ContactsConfig::current();
    let mut kinds: Vec<String> = ContactType::values().into_iter().map(str::to_owned).collect();
    for kind in config.types.kinds() {
        if !kinds.iter().any(|known| known == kind) {
            kinds.push(kind.to_owned());
        }
    }
    kinds
}

fn rules_in(registry: &KindRegistry, kind_type: ContactType, kind: &str) -> Vec<ValueRule> {
    if let Some(rules) = registry.get(kind).map(|definition| definition.rules.clone())
        && !rules.is_empty()
    {
        return rules;
    }
    if let Some(rules) = registry
        .get(kind_type.as_str())
        .map(|definition| definition.rules.clone())
        && !rules.is_empty()
    {
        return rules;
    }
    match kind_type {
        ContactType::Email => vec![ValueRule::Required, ValueRule::Email],
        ContactType::Phone => vec![ValueRule::Required, ValueRule::Phone],
        ContactType::Url => vec![ValueRule::Required, ValueRule::Url],
        _ => vec![ValueRule::Required],
    }
}

fn ucfirst(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

/// One check a contact value must pass: the Rust form of a Laravel rule string in the PHP
/// twin's `contacts.types.*.rules`.
///
/// Like Laravel's, every rule but [`Required`](Self::Required) passes a blank value: a kind
/// without `Required` accepts an empty one.
#[derive(Clone)]
pub enum ValueRule {
    /// Not blank (`required`).
    Required,
    /// An RFC 5322 address (`email`: egulias' `RFCValidation`, at most 254 bytes, no line breaks).
    Email,
    /// A URL with a known scheme (`url`).
    Url,
    /// `+` and 7–15 digits, not starting with 0 (the built-in phone pattern).
    Phone,
    /// At most this many characters (`max:n`).
    MaxLength(usize),
    /// Matches the pattern (`regex:/…/`).
    Regex(Regex),
    /// Passes the check.
    Custom(Arc<dyn Fn(&str) -> bool + Send + Sync>),
}

impl ValueRule {
    /// A rule from a check.
    pub fn custom(check: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self::Custom(Arc::new(check))
    }
}

impl fmt::Debug for ValueRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Required => formatter.write_str("Required"),
            Self::Email => formatter.write_str("Email"),
            Self::Url => formatter.write_str("Url"),
            Self::Phone => formatter.write_str("Phone"),
            Self::MaxLength(max) => formatter.debug_tuple("MaxLength").field(max).finish(),
            Self::Regex(pattern) => formatter.debug_tuple("Regex").field(&pattern.as_str()).finish(),
            Self::Custom(_) => formatter.write_str("Custom(..)"),
        }
    }
}

/// A registered kind, or an override of a built-in one: label, icon and rules, each optional.
#[derive(Debug, Clone, Default)]
pub struct KindDefinition {
    /// The label; `None` (or blank) falls back to the type's.
    pub label: Option<String>,
    /// The icon; `None` (or blank) falls back to the type's.
    pub icon: Option<String>,
    /// The rules a value passes; empty falls back to the type's.
    pub rules: Vec<ValueRule>,
}

impl KindDefinition {
    /// Nothing overridden.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With a label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// With an icon.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// With one more rule.
    #[must_use]
    pub fn rule(mut self, rule: ValueRule) -> Self {
        self.rules.push(rule);
        self
    }

    /// With these rules instead.
    #[must_use]
    pub fn rules(mut self, rules: impl IntoIterator<Item = ValueRule>) -> Self {
        self.rules = rules.into_iter().collect();
        self
    }

    fn label_override(&self) -> Option<&str> {
        self.label.as_deref().filter(|label| !label.is_empty())
    }

    fn icon_override(&self) -> Option<&str> {
        self.icon.as_deref().filter(|icon| !icon.is_empty())
    }
}

/// The registered kinds and the overrides of built-in ones, by kind name, in order.
#[derive(Debug, Clone, Default)]
pub struct KindRegistry(Vec<(String, KindDefinition)>);

impl KindRegistry {
    /// No kinds.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `kind` (or overrides a built-in one); a repeated kind is replaced.
    #[must_use]
    pub fn kind(mut self, kind: impl Into<String>, definition: KindDefinition) -> Self {
        let kind = kind.into();
        if let Some(entry) = self.0.iter_mut().find(|(existing, _)| *existing == kind) {
            entry.1 = definition;
        } else {
            self.0.push((kind, definition));
        }
        self
    }

    /// The definition of `kind`, if registered.
    pub fn get(&self, kind: &str) -> Option<&KindDefinition> {
        self.0
            .iter()
            .find(|(name, _)| name == kind)
            .map(|(_, definition)| definition)
    }

    /// The registered kind names, in order.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }

    /// Checks every kind name: not blank, at most 255 characters (the `type` column).
    ///
    /// # Errors
    ///
    /// [`ContactsError::InvalidConfiguration`] naming the kind.
    pub fn validate(&self) -> Result<(), ContactsError> {
        for (kind, _) in &self.0 {
            if normalize::php_trim(kind).is_empty() || kind.chars().count() > 255 {
                return Err(ContactsError::InvalidConfiguration(format!(
                    "Configuration value [contacts.types] must be a map keyed by kind name, [{kind}] given."
                )));
            }
        }
        Ok(())
    }
}
