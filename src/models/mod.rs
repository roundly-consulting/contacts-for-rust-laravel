//! The package's model.

mod contact;

pub(crate) use contact::owner_key;
pub use contact::{Contact, ContactFactory, scopes};
