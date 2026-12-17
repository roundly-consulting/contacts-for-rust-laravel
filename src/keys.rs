//! Owner keys (the PHP twin's `contacts.key_type`): the type of the `owner_id` column, chosen at
//! build time because a model's field type can't change at runtime.
//!
//! The default build stores integer owner keys (`CONTACTS_KEY_TYPE=bigint`). The `uuid-keys`
//! feature stores UUIDs (`uuid`), the `ulid-keys` feature ULIDs (`ulid`); `CONTACTS_KEY_TYPE`
//! must name the build's type or the boot fails.

use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};

#[cfg(all(feature = "ulid-keys", feature = "uuid-keys"))]
compile_error!("enable one of the `ulid-keys` and `uuid-keys` features, not both");

/// An owner's key as the `owner_id` column stores it: an integer by default.
#[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
pub type OwnerKey = i64;
/// An owner's key as the `owner_id` column stores it (the `ulid-keys` feature): the framework's
/// `Ulid`, bound and stored lower case as PHP's `HasUlids` writes it.
#[cfg(feature = "ulid-keys")]
pub type OwnerKey = laravel::str::Ulid;
/// An owner's key as the `owner_id` column stores it (the `uuid-keys` feature).
#[cfg(feature = "uuid-keys")]
pub type OwnerKey = laravel::str::Uuid;

/// The owner key type this build stores, as `CONTACTS_KEY_TYPE` names it.
#[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
pub const KEY_TYPE: &str = "bigint";
/// The owner key type this build stores, as `CONTACTS_KEY_TYPE` names it.
#[cfg(feature = "ulid-keys")]
pub const KEY_TYPE: &str = "ulid";
/// The owner key type this build stores, as `CONTACTS_KEY_TYPE` names it.
#[cfg(feature = "uuid-keys")]
pub const KEY_TYPE: &str = "uuid";

/// `owner`'s key as this build stores it, only in its canonical spelling, so one owner never
/// answers to two keys: an integer as `5` or `"5"` (never `"05"`, `"+5"` or `" 5"`); a UUID in its
/// lowercase hyphenated form; a ULID in its 26 characters, all upper or all lower case. Any other
/// key gives `None`.
pub fn parse(owner: &ModelRef) -> Option<OwnerKey> {
    parse_key(&owner.id)
}

#[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
fn parse_key(key: &RefKey) -> Option<OwnerKey> {
    key.as_int()
}

/// A UUID only in its lowercase hyphenated form, the one `Uuid` prints.
#[cfg(feature = "uuid-keys")]
fn parse_key(key: &RefKey) -> Option<OwnerKey> {
    match key {
        RefKey::String(id) => id.parse::<OwnerKey>().ok().filter(|uuid| uuid.to_string() == *id),
        RefKey::Int(_) => None,
    }
}

/// A ULID in its 26 characters, all lower case (as PHP's `HasUlids` stores it and `Ulid` prints
/// it) or all upper case; never mixed, which `Ulid`'s own parser would read. Either reads as the
/// lower-case key.
#[cfg(feature = "ulid-keys")]
fn parse_key(key: &RefKey) -> Option<OwnerKey> {
    match key {
        RefKey::String(id) => package_toolkit_for_rust_laravel::ulid::parse_one_case(id),
        RefKey::Int(_) => None,
    }
}
