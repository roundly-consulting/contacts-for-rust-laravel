use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::error::Result;
use crate::kinds;
use crate::models::Contact;

/// An owner's live primary contact of a kind (PHP `ContactBook::primary()`).
#[derive(Debug, Clone, Copy, Default)]
pub struct FindPrimaryContact;

impl FindPrimaryContact {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// `owner`'s primary contact of `kind`.
    ///
    /// # Errors
    ///
    /// When the query fails, and an owner without an integer key.
    pub async fn execute(&self, owner: &ModelRef, kind: &str) -> Result<Option<Contact>> {
        Ok(Contact::of_owner(owner)?
            .filter(Contact::kind.eq(kinds::kind_of(kind)))
            .filter(Contact::is_primary.eq(true))
            .first()
            .await?)
    }
}
