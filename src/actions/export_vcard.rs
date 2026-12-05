use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::list_contacts::ListContacts;
use crate::data::OwnerName;
use crate::error::Result;
use crate::vcard;

/// An owner's live contacts as one vCard 3.0 (PHP `VCardExporter::forOwner()`), headed with the
/// owner's name.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExportVCard {
    list: ListContacts,
}

impl ExportVCard {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// The card of `owner`'s contacts.
    ///
    /// # Errors
    ///
    /// When the query fails, and an owner without an integer key.
    pub async fn execute(&self, owner: &ModelRef, name: &OwnerName) -> Result<String> {
        let contacts = self.list.execute(owner, None).await?;
        Ok(vcard::for_owner(&contacts, name))
    }
}
