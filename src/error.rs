//! The package's errors (the PHP `ContactException` family). Every message of the package's own
//! is translated (`contacts::errors.*`); none carries a contact's value, a token or a hash.

use addresses_for_rust_laravel::AddressesError;
use connections_for_rust_laravel::ConnectionsError;
use package_toolkit_for_rust_laravel::translation;

fn trans(key: &str, replace: &[(&str, &str)]) -> String {
    translation::trans_with(&format!("{}::errors.{key}", crate::NAMESPACE), replace)
}

/// Everything the package can fail with.
#[derive(Debug, Clone, thiserror::Error, laravel::errors::Status)]
pub enum ContactsError {
    /// The value isn't valid for its kind (`InvalidContactValue::forType`). Names the kind only.
    #[error("{}", trans("invalid_value", &[("type", .kind.as_str())]))]
    #[status(422)]
    InvalidValue {
        /// The raw kind.
        kind: String,
    },

    /// A structured address on a kind other than `address`
    /// (`InvalidContactValue::structuredAddressOn`).
    #[error("{}", trans("structured_address_kind", &[("type", .kind.as_str())]))]
    #[status(422)]
    StructuredAddressOnKind {
        /// The raw kind.
        kind: String,
    },

    /// No pending token, or a wrong one (`InvalidVerificationToken`).
    #[error("{}", trans("invalid_verification_token", &[]))]
    #[status(422)]
    InvalidVerificationToken,

    /// The pending token has expired (`VerificationExpired`).
    #[error("{}", trans("verification_expired", &[]))]
    #[status(422)]
    VerificationExpired,

    /// The guess spent the token's last attempt; it is void (`VerificationAttemptsExceeded`, a
    /// kind of invalid token in PHP: see [`is_invalid_token`](Self::is_invalid_token)).
    #[error("{}", trans("verification_attempts_exceeded", &[]))]
    #[status(429)]
    VerificationAttemptsExceeded,

    /// The contact belongs to another owner (`ContactNotOwned`).
    #[error("{}", trans("not_owned", &[]))]
    #[status(403)]
    NotOwned,

    /// An owner-less contact can't be primary while `CONTACTS_REQUIRE_OWNER_FOR_PRIMARY` is on
    /// (`PrimaryContactConflict::requiresOwner`).
    #[error("{}", trans("primary_requires_owner", &[]))]
    #[status(409)]
    PrimaryRequiresOwner,

    /// A deleted contact can't be primary (`PrimaryContactConflict::trashed`).
    #[error("{}", trans("primary_trashed", &[]))]
    #[status(409)]
    PrimaryTrashed,

    /// The relationship kind isn't in `CONTACTS_RELATIONSHIP_KINDS`
    /// (`RelationshipException::unknownKind`).
    #[error("{}", trans("unknown_relationship_kind", &[("kind", .0.as_str())]))]
    #[status(422)]
    UnknownRelationshipKind(String),

    /// A contact related to itself (`RelationshipException::toSelf`).
    #[error("{}", trans("related_to_self", &[]))]
    #[status(422)]
    RelatedToSelf,

    /// The contact has no stored row.
    #[error("{}", trans("contact_not_found", &[("id", &.0.to_string())]))]
    #[status(404)]
    NotFound(i64),

    /// The owner's key isn't an integer (only `bigint` owner keys are supported).
    #[error("{}", trans("unsupported_owner_key", &[("owner", .0.as_str()), ("type", crate::keys::KEY_TYPE)]))]
    UnsupportedKey(String),

    /// The configuration is invalid.
    #[error("{0}")]
    InvalidConfiguration(String),

    /// The structured address failed.
    #[error(transparent)]
    Addresses(AddressesError),

    /// The relationship's connection failed.
    #[error(transparent)]
    Connections(ConnectionsError),

    /// A database or framework failure.
    #[error("{0}")]
    Framework(laravel::Error),
}

impl From<laravel::Error> for ContactsError {
    fn from(error: laravel::Error) -> Self {
        Self::lift(error)
    }
}

impl From<AddressesError> for ContactsError {
    fn from(error: AddressesError) -> Self {
        match error {
            AddressesError::Framework(inner) => Self::lift(inner),
            other => Self::Addresses(other),
        }
    }
}

impl From<ConnectionsError> for ContactsError {
    fn from(error: ConnectionsError) -> Self {
        match error {
            ConnectionsError::Framework(inner) => Self::lift(inner),
            other => Self::Connections(other),
        }
    }
}

impl ContactsError {
    /// The error as it is, when a framework error wraps one.
    #[must_use]
    pub fn lift(error: laravel::Error) -> Self {
        if let Some(own) = error.downcast_ref::<Self>() {
            return own.clone();
        }
        if let Some(addresses) = error.downcast_ref::<AddressesError>() {
            return Self::Addresses(addresses.clone());
        }
        if let Some(connections) = error.downcast_ref::<ConnectionsError>() {
            return Self::Connections(connections.clone());
        }
        Self::Framework(error)
    }

    /// Whether the token was refused: wrong, missing or out of attempts (PHP's
    /// `VerificationAttemptsExceeded` extends `InvalidVerificationToken`).
    pub fn is_invalid_token(&self) -> bool {
        matches!(
            self,
            Self::InvalidVerificationToken | Self::VerificationAttemptsExceeded
        )
    }

    /// The error as a framework error, unwrapping a framework error the package wrapped, so a
    /// transaction still sees a deadlock (and retries) or a unique violation underneath.
    pub(crate) fn into_framework(self) -> laravel::Error {
        match self {
            Self::Framework(inner) => inner,
            other => laravel::Error::from(other),
        }
    }

    /// Whether a unique index refused the write (a racing primary).
    pub(crate) fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Framework(error) if laravel::db::is_unique_violation(error))
    }
}

/// The package's result.
pub type Result<T, E = ContactsError> = std::result::Result<T, E>;
