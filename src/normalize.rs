//! Value normalisation per kind, the PHP twin's `ContactValueNormalizer`: emails lower-cased,
//! phones to an international form, URLs given a scheme, everything else trimmed.

use std::sync::LazyLock;

use regex::Regex;

use crate::config::ContactsConfig;
use crate::kinds::ContactType;

/// Dialling codes whose national trunk 0 is part of the number (Italy, San Marino).
const LEADING_ZERO_KEPT: [&str; 2] = ["39", "378"];

/// PHP's `trim()`: spaces, tabs, line breaks, NUL and vertical tabs, nothing else.
pub fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{0B}'])
}

/// `value` normalised for `kind`, with the configured default country code.
pub fn normalize(kind: ContactType, value: &str) -> String {
    let config = ContactsConfig::current();
    normalize_with(kind, value, config.default_country_code.digits())
}

/// `value` normalised for `kind`, with `country_code` for national phone numbers.
pub fn normalize_with(kind: ContactType, value: &str, country_code: Option<&str>) -> String {
    match kind {
        ContactType::Email => php_trim(value).to_lowercase(),
        ContactType::Phone => phone(value, country_code),
        ContactType::Url => url(value),
        _ => php_trim(value).to_owned(),
    }
}

/// `+44 (0)20 …`: the bracketed trunk 0 is dialled nationally only.
static TRUNK_IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used)] // A literal pattern.
    Regex::new(r"^(\+[0-9]{1,3})[\t\n\x0B\x0C\r ]*\(0\)").expect("valid pattern")
});

/// A scheme: `https://`, `ftp://`, `custom+scheme://`.
static SCHEME: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used)] // A literal pattern.
    Regex::new(r"(?i-u)^[a-z][a-z0-9+.\-]*://").expect("valid pattern")
});

fn phone(value: &str, country_code: Option<&str>) -> String {
    let trimmed = php_trim(value);
    let trimmed = TRUNK_IN_BRACKETS.replace(trimmed, "$1");
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return trimmed.into_owned();
    }
    if trimmed.starts_with('+') {
        return format!("+{digits}");
    }
    if let Some(rest) = digits.strip_prefix("00") {
        return format!("+{rest}");
    }
    let Some(country_code) = country_code else {
        return digits;
    };
    let digits = match digits.strip_prefix('0') {
        Some(rest) if !LEADING_ZERO_KEPT.contains(&country_code) => rest,
        _ => digits.as_str(),
    };
    format!("+{country_code}{digits}")
}

fn url(value: &str) -> String {
    let trimmed = php_trim(value);
    if trimmed.is_empty() || SCHEME.is_match(trimmed) {
        return trimmed.to_owned();
    }
    format!("https://{trimmed}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn php_trim_keeps_other_whitespace() {
        assert_eq!(php_trim("\t\0 x \u{0B}\n"), "x");
        assert_eq!(php_trim("\u{A0}x\u{0C}"), "\u{A0}x\u{0C}");
    }

    #[test]
    fn phones_take_the_country_code() {
        assert_eq!(
            normalize_with(ContactType::Phone, "0900 123 456", Some("421")),
            "+421900123456"
        );
        assert_eq!(normalize_with(ContactType::Phone, "06 1234", Some("39")), "+39061234");
        assert_eq!(normalize_with(ContactType::Phone, "abc", Some("421")), "abc");
    }
}
