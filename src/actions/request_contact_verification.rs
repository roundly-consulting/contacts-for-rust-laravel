use crypto_for_rust_laravel::codec::hex;
use crypto_for_rust_laravel::random;
use laravel::event;
use laravel::model::update;

use super::group;
use crate::config::{ContactsConfig, VerificationStyle};
use crate::data::VerificationToken;
use crate::error::{ContactsError, Result};
use crate::events::ContactVerificationRequested;
use crate::models::Contact;
use crate::time;

/// Starts a verification of a contact's value (PHP `RequestContactVerificationAction`): a fresh
/// numeric code (`CONTACTS_VERIFICATION_STYLE=code`) or hex token, of which only a bcrypt hash
/// is stored, valid for `CONTACTS_VERIFICATION_TTL` minutes with a fresh wrong-guess budget. The
/// previous token is gone. Dispatches `ContactVerificationRequested` with the plain token for a
/// listener to deliver.
#[derive(Debug, Clone, Copy, Default)]
pub struct RequestContactVerification;

impl RequestContactVerification {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Requests a verification of `contact` and returns the plain token; `contact` is refreshed
    /// to the stored row (PHP refreshes the model in place).
    ///
    /// # Errors
    ///
    /// [`ContactsError::NotFound`] when the row is gone, and a failure to hash.
    pub async fn execute(&self, contact: &mut Contact) -> Result<VerificationToken> {
        let config = ContactsConfig::current();
        let plain = Self::generate(&config)?;
        // Hashed before the row is locked: bcrypt is deliberately slow.
        let hash = laravel::hash::make(plain.expose()).await?;
        let expires_at = time::minutes_from_now(config.verification_ttl.get());
        let id = contact.id;
        let stored = group::transaction(async || {
            let mut stored = group::stored(id, true).await?;
            update!(stored {
                verification_token: Some(hash.clone()),
                verification_expires_at: Some(expires_at),
                verification_attempts: 0_i64,
            })
            .await?;
            Ok(stored)
        })
        .await?;
        contact.clone_from(&stored);
        event::dispatch(ContactVerificationRequested {
            contact: stored,
            plain_token: plain.clone(),
        })
        .await?;
        Ok(plain)
    }

    fn generate(config: &ContactsConfig) -> Result<VerificationToken> {
        let token = match config.verification_style {
            VerificationStyle::Token => {
                let length = usize::try_from(config.verification_token_length.get()).unwrap_or(32);
                random::bytes(length).map(hex::encode)
            }
            VerificationStyle::Code => {
                let length = usize::try_from(config.verification_code_length.get()).unwrap_or(6);
                random::numeric(length)
            }
        };
        token
            .map(VerificationToken::new)
            .map_err(|error| ContactsError::Framework(laravel::Error::from(error)))
    }
}
