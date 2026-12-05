use connections_for_rust_laravel::{ConnectionQuery, connections};
use laravel::model::Model;
use serde_json::Value;

use crate::error::Result;
use crate::models::Contact;

/// The live contacts a contact is related to under a kind, in the order the relations were made
/// (PHP `HasContactRelations::relationsOfKind`). Inactive relations count only while
/// `CONNECTIONS_ENFORCE_ACTIVE_ON_CHECK` is off.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListRelations;

impl ListRelations {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// The contacts `contact` is related to under `kind`.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn execute(&self, contact: &Contact, kind: &str) -> Result<Vec<Contact>> {
        let query = ConnectionQuery::from_connector(&contact.reference())
            .to_type(Contact::META.morph)
            .checked();
        let edges = connections().await?.list(query).await?;
        let ids: Vec<i64> = edges
            .iter()
            .filter(|edge| edge.meta_value("kind") == Some(&Value::String(kind.to_owned())))
            .map(|edge| edge.connectable_id)
            .collect();
        related(ids).await
    }
}

/// The live contacts of `ids`, in that order.
pub(crate) async fn related(ids: Vec<i64>) -> Result<Vec<Contact>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let found = Contact::not_trashed()
        .filter(Contact::id.is_in(ids.clone()))
        .get()
        .await?;
    Ok(ids
        .iter()
        .filter_map(|id| found.iter().find(|contact| contact.id == *id).cloned())
        .collect())
}
