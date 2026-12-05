//! The package settings (`CONTACTS_*`), the PHP twin's `config/contacts.php`.

use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use laravel::config::Section;
use laravel::context::Context;
use regex::Regex;

use crate::error::ContactsError;
use crate::kinds::KindRegistry;
use crate::normalize::php_trim;

/// The package's settings, read from the environment.
///
/// The kind registry is code-only (the PHP `contacts.types` array); set it from a provider's
/// `config`:
///
/// ```ignore
/// config.section_mut::<ContactsConfig>().types = KindRegistry::new()
///     .kind("whatsapp", KindDefinition::new().label("WhatsApp").icon("chat-bubble").rule(ValueRule::Phone));
/// ```
#[derive(Clone, Debug, Section)]
pub struct ContactsConfig {
    /// Run the package migrations (`CONTACTS_RUN_MIGRATIONS`); off when the host copies them.
    #[env("CONTACTS_RUN_MIGRATIONS", default = true)]
    pub run_migrations: bool,

    /// The table (`CONTACTS_TABLE`): only `contacts`, the model's table, is supported.
    #[env("CONTACTS_TABLE", default = "contacts")]
    pub table: String,

    /// The owners' key type (`CONTACTS_KEY_TYPE`: `bigint`, `uuid` or `ulid`, trimmed, any case;
    /// blank means `bigint`). It must name the type this build stores: `bigint` by default,
    /// `uuid` with the `uuid-keys` feature, `ulid` with `ulid-keys` ([`crate::keys`]).
    #[env("CONTACTS_KEY_TYPE", default = "bigint")]
    pub key_type: String,

    /// The first contact of a kind an owner gets becomes its primary (`CONTACTS_AUTO_PRIMARY`).
    #[env("CONTACTS_AUTO_PRIMARY", default = true)]
    pub auto_primary: bool,

    /// Only owned contacts may be primary (`CONTACTS_REQUIRE_OWNER_FOR_PRIMARY`).
    #[env("CONTACTS_REQUIRE_OWNER_FOR_PRIMARY", default = false)]
    pub require_owner_for_primary: bool,

    /// The dialling code national phone numbers get (`CONTACTS_DEFAULT_COUNTRY_CODE`, `421` or
    /// `+421`); unset or blank: none.
    #[env("CONTACTS_DEFAULT_COUNTRY_CODE", default = "")]
    pub default_country_code: CountryCode,

    /// Minutes a verification token stays valid (`CONTACTS_VERIFICATION_TTL`, 1–525600).
    #[env("CONTACTS_VERIFICATION_TTL", default = "60")]
    pub verification_ttl: Bounded<1, 525_600, 60>,

    /// A numeric `code` or a random `token` (`CONTACTS_VERIFICATION_STYLE`).
    #[env("CONTACTS_VERIFICATION_STYLE", default = "code")]
    pub verification_style: VerificationStyle,

    /// Digits of a code (`CONTACTS_VERIFICATION_CODE_LENGTH`, 1–72).
    #[env("CONTACTS_VERIFICATION_CODE_LENGTH", default = "6")]
    pub verification_code_length: Bounded<1, 72, 6>,

    /// Random bytes of a token, hex-encoded to twice as many characters
    /// (`CONTACTS_VERIFICATION_TOKEN_LENGTH`, 1–36: bcrypt reads 72 characters).
    #[env("CONTACTS_VERIFICATION_TOKEN_LENGTH", default = "32")]
    pub verification_token_length: Bounded<1, 36, 32>,

    /// Wrong guesses a token survives (`CONTACTS_VERIFICATION_MAX_ATTEMPTS`, 1–1000).
    #[env("CONTACTS_VERIFICATION_MAX_ATTEMPTS", default = "5")]
    pub verification_max_attempts: Bounded<1, 1000, 5>,

    /// The relationship kinds `relate_to` accepts (`CONTACTS_RELATIONSHIP_KINDS`): `kind` or
    /// `kind=Label`, comma-separated. Empty: any kind.
    #[env("CONTACTS_RELATIONSHIP_KINDS", default = "")]
    pub relationship_kinds: RelationshipKinds,

    /// Custom kinds and overrides of the built-in ones (label, icon, rules); code-only.
    pub types: KindRegistry,
}

impl ContactsConfig {
    /// The running application's settings; the defaults outside one (a plain `#[test]`, a task
    /// spawned without the context) or before the provider registered them.
    #[must_use]
    pub fn current() -> Self {
        Context::current()
            .and_then(|_| laravel::config().get::<Self>().cloned())
            .unwrap_or_default()
    }

    /// Checks what the environment parser can't: the table, the key type and the kind registry.
    ///
    /// # Errors
    ///
    /// [`ContactsError::InvalidConfiguration`] naming the setting.
    pub fn validate(&self) -> Result<(), ContactsError> {
        if self.table != "contacts" {
            return Err(ContactsError::InvalidConfiguration(format!(
                "[CONTACTS_TABLE] must be \"contacts\": the Rust twin's model table is fixed, [{}] given.",
                self.table
            )));
        }
        let key_type = self.key_type.trim().to_ascii_lowercase();
        let key_type = if key_type.is_empty() {
            "bigint".to_owned()
        } else {
            key_type
        };
        if !matches!(key_type.as_str(), "bigint" | "uuid" | "ulid") {
            return Err(ContactsError::InvalidConfiguration(format!(
                "[CONTACTS_KEY_TYPE] must be one of bigint, uuid, ulid, [{}] given.",
                self.key_type
            )));
        }
        if key_type != crate::keys::KEY_TYPE {
            return Err(ContactsError::InvalidConfiguration(format!(
                "[CONTACTS_KEY_TYPE] is [{key_type}], but this build stores [{}] owner keys: enable the `{key_type}` build of contacts-for-rust-laravel (the `uuid-keys` or `ulid-keys` feature, or neither for bigint).",
                crate::keys::KEY_TYPE
            )));
        }
        self.types.validate()
    }
}

/// An integer setting from `MIN` to `MAX`; blank means `DEFAULT`, as PHP reads a bare `KEY=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounded<const MIN: i64, const MAX: i64, const DEFAULT: i64>(i64);

impl<const MIN: i64, const MAX: i64, const DEFAULT: i64> Bounded<MIN, MAX, DEFAULT> {
    /// The value, or an error when it's outside `MIN..=MAX`.
    ///
    /// # Errors
    ///
    /// When it's out of range.
    pub fn new(value: i64) -> Result<Self, String> {
        if (MIN..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(format!("must be an integer from {MIN} to {MAX}, [{value}] given"))
        }
    }

    /// The value.
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl<const MIN: i64, const MAX: i64, const DEFAULT: i64> Default for Bounded<MIN, MAX, DEFAULT> {
    fn default() -> Self {
        Self(DEFAULT)
    }
}

impl<const MIN: i64, const MAX: i64, const DEFAULT: i64> FromStr for Bounded<MIN, MAX, DEFAULT> {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let trimmed = php_trim(value);
        if trimmed.is_empty() {
            return Ok(Self::default());
        }
        let parsed = trimmed
            .parse::<i64>()
            .map_err(|_| format!("must be an integer from {MIN} to {MAX}, [{value}] given"))?;
        Self::new(parsed)
    }
}

impl<const MIN: i64, const MAX: i64, const DEFAULT: i64> From<&str> for Bounded<MIN, MAX, DEFAULT> {
    /// A default written in code.
    ///
    /// # Panics
    ///
    /// When the text isn't an integer in range: a bad default is a bug in the package.
    fn from(value: &str) -> Self {
        match value.parse() {
            Ok(bounded) => bounded,
            Err(error) => panic!("the default `{value}` {error}"),
        }
    }
}

impl<const MIN: i64, const MAX: i64, const DEFAULT: i64> fmt::Display for Bounded<MIN, MAX, DEFAULT> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A numeric one-time code or a random hex token.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VerificationStyle {
    /// Digits (`code`).
    #[default]
    Code,
    /// Random bytes, hex-encoded (`token`).
    Token,
}

impl FromStr for VerificationStyle {
    type Err = String;

    /// `code` or `token`; blank is `code`. Anything else is refused, so a typo never downgrades
    /// a token to a code.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match php_trim(value) {
            "" | "code" => Ok(Self::Code),
            "token" => Ok(Self::Token),
            _ => Err(format!("must be one of [code, token], [{value}] given")),
        }
    }
}

impl From<&str> for VerificationStyle {
    /// # Panics
    ///
    /// On a style other than `code` or `token`: only compile-time defaults come through here.
    fn from(value: &str) -> Self {
        match value.parse() {
            Ok(style) => style,
            Err(error) => panic!("{error}"),
        }
    }
}

impl fmt::Display for VerificationStyle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Code => "code",
            Self::Token => "token",
        })
    }
}

/// The dialling code national phone numbers get: `None` when unset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CountryCode(Option<String>);

/// The PHP twin's `^\s*\+?[\d\s-]+$` (ASCII classes, no `u` flag).
static COUNTRY_CODE_SHAPE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used)] // A literal pattern.
    Regex::new(r"^[\t\n\x0B\x0C\r ]*\+?[0-9\t\n\x0B\x0C\r -]+$").expect("valid pattern")
});

impl CountryCode {
    /// No code.
    #[must_use]
    pub const fn none() -> Self {
        Self(None)
    }

    /// The digits (`421`), or `None` when unset.
    pub fn digits(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl FromStr for CountryCode {
    type Err = String;

    /// `421`, `+421`, `1-264` or `1 264`: one to four digits, not starting with 0. Blank is
    /// unset. The PHP twin's `ContactsConfig::defaultCountryCode()`.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if php_trim(value).is_empty() {
            return Ok(Self(None));
        }
        let digits: String = if COUNTRY_CODE_SHAPE.is_match(value) {
            value.chars().filter(char::is_ascii_digit).collect()
        } else {
            String::new()
        };
        if (1..=4).contains(&digits.len()) && !digits.starts_with('0') {
            Ok(Self(Some(digits)))
        } else {
            Err(format!("must be a dialling code such as 421 or +421, [{value}] given"))
        }
    }
}

impl From<&str> for CountryCode {
    /// # Panics
    ///
    /// On a malformed code: only compile-time defaults come through here.
    fn from(value: &str) -> Self {
        match value.parse() {
            Ok(code) => code,
            Err(error) => panic!("{error}"),
        }
    }
}

impl fmt::Display for CountryCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.as_deref().unwrap_or(""))
    }
}

/// The relationship kinds `relate_to` accepts, each with an optional label; empty: any kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelationshipKinds(Vec<(String, Option<String>)>);

impl RelationshipKinds {
    /// No allow-list: any kind.
    #[must_use]
    pub fn any() -> Self {
        Self::default()
    }

    /// Adds `kind` with an optional label; a repeated kind takes the new label.
    #[must_use]
    pub fn with(mut self, kind: impl Into<String>, label: Option<impl Into<String>>) -> Self {
        let kind = kind.into();
        let label = label.map(Into::into);
        if let Some(entry) = self.0.iter_mut().find(|(existing, _)| *existing == kind) {
            entry.1 = label;
        } else {
            self.0.push((kind, label));
        }
        self
    }

    /// Whether `kind` may be used: always with an empty list.
    pub fn allows(&self, kind: &str) -> bool {
        self.0.is_empty() || self.0.iter().any(|(allowed, _)| allowed == kind)
    }

    /// The listed kinds with their labels, in order.
    pub fn entries(&self) -> &[(String, Option<String>)] {
        &self.0
    }
}

impl FromStr for RelationshipKinds {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut kinds = Self::default();
        for entry in value.split(',') {
            let (kind, label) = match entry.split_once('=') {
                Some((kind, label)) => (php_trim(kind), Some(php_trim(label))),
                None => (php_trim(entry), None),
            };
            if kind.is_empty() {
                if label.is_some() {
                    return Err(format!("has an entry without a kind: [{entry}]"));
                }
                continue;
            }
            kinds = kinds.with(kind, label.filter(|label| !label.is_empty()));
        }
        Ok(kinds)
    }
}

impl From<&str> for RelationshipKinds {
    /// # Panics
    ///
    /// On a malformed list: only compile-time defaults come through here.
    fn from(value: &str) -> Self {
        match value.parse() {
            Ok(kinds) => kinds,
            Err(error) => panic!("{error}"),
        }
    }
}

impl fmt::Display for RelationshipKinds {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rendered: Vec<String> = self
            .0
            .iter()
            .map(|(kind, label)| match label {
                Some(label) => format!("{kind}={label}"),
                None => kind.clone(),
            })
            .collect();
        formatter.write_str(&rendered.join(","))
    }
}
