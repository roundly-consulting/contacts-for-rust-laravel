//! The verification calls as one handle (PHP `ContactVerification`).

use laravel::time::Timestamp;

use crate::data::VerificationToken;
use crate::error::Result;
use crate::models::Contact;

/// `contacts().await?.verification()`: request, confirm and mark verifications. Every call goes
/// through [`contacts()`](crate::contacts), so a test's fake sees it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContactVerification;

impl ContactVerification {
    /// Starts a verification of `contact` and returns the plain token; `contact` is refreshed
    /// to the stored row.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::request_verification`](crate::ContactsApi::request_verification).
    pub async fn request(&self, contact: &mut Contact) -> Result<VerificationToken> {
        crate::contacts().await?.request_verification(contact).await
    }

    /// Confirms `contact`'s pending verification with `token`.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::confirm_verification`](crate::ContactsApi::confirm_verification).
    pub async fn confirm(&self, contact: &Contact, token: &str) -> Result<Contact> {
        crate::contacts().await?.confirm_verification(contact, token).await
    }

    /// Marks `contact` verified, at `at` or now.
    ///
    /// # Errors
    ///
    /// See [`ContactsApi::mark_verified`](crate::ContactsApi::mark_verified).
    pub async fn mark_verified(&self, contact: &Contact, at: Option<Timestamp>) -> Result<Contact> {
        crate::contacts().await?.mark_verified(contact, at).await
    }
}
