//! The package's events, with the PHP twin's names and payloads.
//!
//! Each waits for the surrounding transaction to commit (immediately outside one), so a write
//! that rolls back never announces itself.

use laravel::event::Event;

use crate::data::VerificationToken;
use crate::models::Contact;

/// A contact was added.
#[derive(Debug, Clone, Event)]
pub struct ContactAdded {
    /// The contact.
    pub contact: Contact,
}

/// A contact was written over.
#[derive(Debug, Clone, Event)]
pub struct ContactUpdated {
    /// The contact, as stored after the write.
    pub contact: Contact,
}

/// A contact was trashed (PHP: only `DeleteContactAction` fires it). A permanent delete
/// (`force_delete`, or the model's own `delete()`) fires the framework's `Deleted<Contact>`
/// model event instead.
#[derive(Debug, Clone, Event)]
pub struct ContactDeleted {
    /// The contact.
    pub contact: Contact,
}

/// A trashed contact was restored, with the addresses and relationship edges trashed with it.
/// Rust only: PHP hosts listen for Eloquent's `restored`.
#[derive(Debug, Clone, Event)]
pub struct ContactRestored {
    /// The contact, as stored after the restore.
    pub contact: Contact,
}

/// A verification was requested: deliver the plain token (email, SMS, …) from a listener.
#[derive(Debug, Clone, Event)]
pub struct ContactVerificationRequested {
    /// The contact, holding the token's hash.
    pub contact: Contact,
    /// The plain token; its `Debug` is redacted.
    pub plain_token: VerificationToken,
}

/// A contact's value was verified.
#[derive(Debug, Clone, Event)]
pub struct ContactVerified {
    /// The contact.
    pub contact: Contact,
}

/// A contact became its owner's primary contact of its kind.
#[derive(Debug, Clone, Event)]
pub struct PrimaryContactChanged {
    /// The new primary contact, as stored.
    pub contact: Contact,
    /// The contact that held the slot before, if any (as it was read before its demotion).
    pub previous: Option<Contact>,
}
