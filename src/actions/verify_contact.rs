use laravel::event;
use laravel::model::update;
use laravel::time::Timestamp;

use super::group;
use crate::error::Result;
use crate::events::ContactVerified;
use crate::models::Contact;
use crate::time;

/// Marks a contact verified without a token, at `at` or now (PHP `VerifyContactAction`), e.g.
/// after the host proved ownership another way. A contact already verified is returned as it
/// is. Dispatches `ContactVerified`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VerifyContact;

impl VerifyContact {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Marks `contact` verified and returns it as stored.
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotFound`](crate::ContactsError::NotFound) when the row is gone.
    pub async fn execute(&self, contact: &Contact, at: Option<Timestamp>) -> Result<Contact> {
        if contact.verified_at.is_some() {
            return Ok(contact.clone());
        }
        let mut stored = group::stored(contact.id, false).await?;
        let at = at.map_or_else(time::now, time::second);
        update!(stored { verified_at: Some(at) }).await?;
        event::dispatch(ContactVerified {
            contact: stored.clone(),
        })
        .await?;
        Ok(stored)
    }
}
