//! Value validation per kind: the PHP twin's `ValidContactValue::passes()`, with Laravel's
//! `required`, `email` and `url` rules ported by hand so the verdicts match PHP's.

pub mod email;
pub mod url;

use std::sync::LazyLock;

use regex::Regex;

use crate::kinds::{self, ContactType, ValueRule};
use crate::normalize::php_trim;

/// The most characters a stored value holds (`varchar(255)`).
pub const MAX_LENGTH: usize = 255;

/// The built-in phone pattern: `^\+?[1-9]\d{6,14}$` (ASCII digits).
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used)] // A literal pattern.
    Regex::new(r"^\+?[1-9][0-9]{6,14}\n?$").expect("valid pattern")
});

/// Whether `value`, once normalised for `kind_type`, is a valid value of `kind` (the type's
/// own value when `None`): at most [`MAX_LENGTH`] characters and passing the kind's rules.
pub fn passes(kind_type: ContactType, value: &str, kind: Option<&str>) -> bool {
    let normalized = kind_type.normalize(value);
    if normalized.chars().count() > MAX_LENGTH {
        return false;
    }
    let rules = match kind {
        Some(kind) => kinds::rules(kind),
        None => kind_type.rules(),
    };
    check(&rules, &normalized)
}

/// Whether `value` passes every rule. A blank value only fails [`ValueRule::Required`], as
/// Laravel skips its other (non-implicit) rules for it.
pub fn check(rules: &[ValueRule], value: &str) -> bool {
    if php_trim(value).is_empty() {
        return !rules.iter().any(|rule| matches!(rule, ValueRule::Required));
    }
    rules.iter().all(|rule| match rule {
        ValueRule::Required => true,
        ValueRule::Email => email::is_valid(value),
        ValueRule::Url => url::is_valid(value),
        ValueRule::Phone => PHONE.is_match(value),
        ValueRule::MaxLength(max) => value.chars().count() <= *max,
        ValueRule::Regex(pattern) => pattern.is_match(value),
        ValueRule::Custom(passes) => passes(value),
    })
}
