use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::error::Result;
use crate::kinds;
use crate::models::Contact;

/// An owner's live contacts by position, then key (PHP `ContactBook::all()` / `ofType()`), of
/// one kind when given.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListContacts;

impl ListContacts {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// `owner`'s contacts, of `kind` when given.
    ///
    /// # Errors
    ///
    /// When the query fails, and an owner without an integer key.
    pub async fn execute(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Vec<Contact>> {
        let query = Contact::of_owner(owner)?;
        let query = match kind {
            Some(kind) => query.filter(Contact::kind.eq(kinds::kind_of(kind))),
            None => query,
        };
        Ok(query.get().await?)
    }
}
