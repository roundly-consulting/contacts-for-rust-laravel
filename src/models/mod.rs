//! The package's model.

mod contact;

pub use contact::{Contact, ContactFactory, scopes};
pub(crate) use contact::{owner_key, parse_key};
