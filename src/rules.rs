//! Validation rules for host input (the PHP twin's `ValidContactValue`,
//! `ValidContactEntryValue` and `ContactRules::kinds()`), for `#[validate(..)]`.
//!
//! ```ignore
//! #[laravel::input(authenticated)]
//! pub struct StoreEmail {
//!     #[validate(required, ValidContactValue::of(ContactType::Email))]
//!     email: String,
//! }
//!
//! #[laravel::input(authenticated)]
//! pub struct ContactEntry {
//!     #[validate(required, ContactKindRule)]
//!     r#type: String,
//!     #[validate(required, ValidContactEntryValue::new())]
//!     value: String,
//! }
//! ```

use laravel::validation::{Field, RuleError, ValidationRule};
use package_toolkit_for_rust_laravel::translation;

use crate::kinds::{self, ContactType};
use crate::validation;

fn invalid(kind: &str) -> String {
    translation::trans_with(
        &format!("{}::errors.invalid_value", crate::NAMESPACE),
        &[("type", kind)],
    )
}

/// The value is valid for a kind: normalised, at most 255 characters, and passing the kind's
/// rules. The failure reads `contacts::errors.invalid_value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidContactValue {
    kind_type: ContactType,
    kind: Option<String>,
}

impl ValidContactValue {
    /// For a built-in type.
    pub fn of(kind_type: ContactType) -> Self {
        Self { kind_type, kind: None }
    }

    /// For any kind: a registered custom kind (`whatsapp`) checks against its own rules.
    pub fn kind(kind: impl AsRef<str>) -> Self {
        let kind = kinds::kind_of(kind);
        Self {
            kind_type: ContactType::from_value_or_custom(Some(&kind)),
            kind: Some(kind),
        }
    }

    /// Whether `value` passes.
    pub fn passes(&self, value: &str) -> bool {
        validation::passes(self.kind_type, value, self.kind.as_deref())
    }

    fn name(&self) -> &str {
        self.kind.as_deref().unwrap_or_else(|| self.kind_type.as_str())
    }
}

impl ValidationRule for ValidContactValue {
    // `ValidationRule` declares `validate` async.
    #[allow(clippy::unused_async_trait_impl)]
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if self.passes(value) => Ok(()),
            None if field.value.is_none() => Ok(()),
            _ => Err(field.reject(invalid(self.name()))),
        }
    }
}

/// The value is valid for the kind its sibling field names (`type` by default), for a
/// repeatable list of entries. An unknown or missing kind is left to the kind's own rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidContactEntryValue {
    type_field: String,
}

impl Default for ValidContactEntryValue {
    fn default() -> Self {
        Self::new()
    }
}

impl ValidContactEntryValue {
    /// Reads the kind from the sibling `type` field.
    pub fn new() -> Self {
        Self::reading("type")
    }

    /// Reads the kind from the sibling `field`.
    pub fn reading(field: impl Into<String>) -> Self {
        Self {
            type_field: field.into(),
        }
    }
}

impl ValidationRule for ValidContactEntryValue {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(kind) = field
            .get(&self.type_field)
            .and_then(|value| value.as_str().map(str::to_owned))
        else {
            return Ok(());
        };
        if !kinds::kinds().contains(&kind) {
            return Ok(());
        }
        ValidContactValue::kind(&kind).validate(field).await
    }
}

/// The value is a kind a contact may be added under: a built-in type or a registered kind
/// (PHP `in:` + `ContactRules::kinds()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContactKindRule;

impl ValidationRule for ContactKindRule {
    // `ValidationRule` declares `validate` async.
    #[allow(clippy::unused_async_trait_impl)]
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(kind) if kinds::kinds().iter().any(|known| known == kind) => Ok(()),
            None if field.value.is_none() => Ok(()),
            _ => Err(field.reject("The selected :attribute is invalid.")),
        }
    }
}
