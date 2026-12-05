use laravel::db::Builder;
use laravel::event;
use laravel::hash::PasswordHash;

use super::group;
use crate::config::ContactsConfig;
use crate::error::{ContactsError, Result};
use crate::events::ContactVerified;
use crate::models::Contact;
use crate::time;

/// Confirms a pending verification with the token the user entered (PHP
/// `ConfirmContactVerificationAction`).
///
/// An expired token fails before an attempt is spent. Each guess reserves one attempt in the
/// database first (so parallel guesses share the budget); the guess that spends the last one
/// voids the token. A right guess marks the contact verified and clears the token. A contact
/// already verified is returned as it is. Dispatches `ContactVerified`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConfirmContactVerification;

impl ConfirmContactVerification {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Checks `token` against `contact`'s pending verification.
    ///
    /// # Errors
    ///
    /// [`ContactsError::InvalidVerificationToken`] for a wrong, replaced or missing token,
    /// [`ContactsError::VerificationExpired`] past its expiry, and
    /// [`ContactsError::VerificationAttemptsExceeded`] once the budget is spent.
    pub async fn execute(&self, contact: &Contact, token: &str) -> Result<Contact> {
        if contact.verified_at.is_some() {
            return Ok(contact.clone());
        }
        let Some(hash) = &contact.verification_token else {
            return Err(ContactsError::InvalidVerificationToken);
        };
        // Before an attempt is spent: the answer doesn't depend on the token, so an expired one
        // costs nothing and reveals nothing.
        if contact
            .verification_expires_at
            .is_some_and(|expires_at| expires_at < laravel::now().timestamp())
        {
            return Err(ContactsError::VerificationExpired);
        }
        let max_attempts = ContactsConfig::current().verification_max_attempts.get();
        let reserved = current(contact.id, hash)
            .filter(Contact::verification_attempts.lt(max_attempts))
            .increment(Contact::verification_attempts, 1)
            .await?;
        if reserved == 0 {
            // The token was replaced or voided since this copy was read, or its budget is
            // already spent (max attempts lowered).
            if current(contact.id, hash).exists().await? {
                void(contact.id, hash).await?;
                return Err(ContactsError::VerificationAttemptsExceeded);
            }
            return Err(ContactsError::InvalidVerificationToken);
        }
        if !laravel::hash::check(token, hash.as_str()).await {
            let attempts = row(contact.id)
                .first()
                .await?
                .map_or(max_attempts, |stored| stored.verification_attempts);
            if attempts >= max_attempts {
                void(contact.id, hash).await?;
                return Err(ContactsError::VerificationAttemptsExceeded);
            }
            return Err(ContactsError::InvalidVerificationToken);
        }
        let verified = current(contact.id, hash)
            .update()
            .verified_at(Some(time::now()))
            .verification_token(None::<PasswordHash>)
            .verification_expires_at(None::<laravel::time::Timestamp>)
            .verification_attempts(0)
            .await?;
        if verified == 0 {
            return Err(ContactsError::InvalidVerificationToken);
        }
        let contact = group::stored(contact.id, false).await?;
        event::dispatch(ContactVerified {
            contact: contact.clone(),
        })
        .await?;
        Ok(contact)
    }
}

fn row(id: i64) -> Builder<Contact> {
    Contact::not_trashed().filter(Contact::id.eq(id))
}

fn current(id: i64, hash: &PasswordHash) -> Builder<Contact> {
    row(id).filter(Contact::verification_token.eq(Some(hash.clone())))
}

async fn void(id: i64, hash: &PasswordHash) -> Result<()> {
    current(id, hash)
        .update()
        .verification_token(None::<PasswordHash>)
        .verification_expires_at(None::<laravel::time::Timestamp>)
        .await?;
    Ok(())
}
