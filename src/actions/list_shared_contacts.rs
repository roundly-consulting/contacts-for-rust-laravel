use connections_for_rust_laravel::{ConnectionQuery, connections};
use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::list_relations::related;
use crate::error::Result;
use crate::models::Contact;

/// The live contacts a model is connected to (PHP `Contacts::sharedWith()`): one shared contact
/// (a supplier) linked to many owners without copies. Inactive connections count only while
/// `CONNECTIONS_ENFORCE_ACTIVE_ON_CHECK` is off.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListSharedContacts;

impl ListSharedContacts {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// The contacts `owner` is connected to.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn execute(&self, owner: &ModelRef) -> Result<Vec<Contact>> {
        let query = ConnectionQuery::from_connector(owner)
            .to_type(Contact::META.morph)
            .checked();
        let edges = connections().await?.list(query).await?;
        related(edges.iter().map(|edge| edge.connectable_id).collect()).await
    }
}
