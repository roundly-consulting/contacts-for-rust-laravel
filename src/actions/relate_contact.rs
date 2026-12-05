use connections_for_rust_laravel::{Connection, HasConnections};
use package_toolkit_for_rust_laravel::reference::ModelRef;
use serde_json::{Map, Value};

use crate::config::ContactsConfig;
use crate::error::{ContactsError, Result};
use crate::models::{Contact, parse_key};

/// Relates a contact to another model under a relationship kind (`works_at`, `spouse_of`): a
/// connection from the contact, with the kind in its meta (PHP `HasContactRelations::relateTo`).
#[derive(Debug, Clone, Copy, Default)]
pub struct RelateContact;

impl RelateContact {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Relates `contact` to `other` under `kind`, with `meta` stored beside the kind.
    ///
    /// # Errors
    ///
    /// [`ContactsError::UnknownRelationshipKind`] for a kind outside
    /// `CONTACTS_RELATIONSHIP_KINDS` (any kind when empty), [`ContactsError::RelatedToSelf`],
    /// and a failed connection.
    pub async fn execute(
        &self,
        contact: &Contact,
        other: &ModelRef,
        kind: &str,
        mut meta: Map<String, Value>,
    ) -> Result<Connection> {
        if !ContactsConfig::current().relationship_kinds.allows(kind) {
            return Err(ContactsError::UnknownRelationshipKind(kind.to_owned()));
        }
        if other.kind == contact.reference().kind && parse_key(other) == Some(contact.id) {
            return Err(ContactsError::RelatedToSelf);
        }
        meta.insert("kind".to_owned(), Value::String(kind.to_owned()));
        Ok(contact.connect_to(other, None, None, Some(meta)).await?)
    }
}
