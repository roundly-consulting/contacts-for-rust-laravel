//! vCard 3.0 export (RFC 2426), the PHP twin's `VCardExporter`: one card from a list of
//! contacts, CRLF line endings, lines folded at 75 octets on character boundaries.

use std::sync::LazyLock;

use regex::Regex;

use crate::data::OwnerName;
use crate::kinds::ContactType;
use crate::models::Contact;
use crate::normalize::php_trim;

const CRLF: &str = "\r\n";

const DEFAULT_NAME: &str = "Contact";

/// The `TYPE` tokens RFC 2426 registers per property.
const ADR_TYPES: [&str; 7] = ["dom", "intl", "postal", "parcel", "home", "work", "pref"];
const TEL_TYPES: [&str; 14] = [
    "home", "msg", "work", "pref", "voice", "fax", "cell", "video", "pager", "bbs", "modem", "car", "isdn", "pcs",
];
const EMAIL_TYPES: [&str; 5] = ["internet", "x400", "pref", "home", "work"];

/// A card of `contacts`, headed with `full_name` (`Contact` when blank). Contacts without a
/// value are skipped.
pub fn for_contacts(contacts: &[Contact], full_name: Option<&str>) -> String {
    build(&contact_lines(contacts), full_name, None)
}

/// A card of an owner's `contacts`, headed with its `name`: the full name, else the structured
/// parts joined, else `Contact`.
pub fn for_owner(contacts: &[Contact], name: &OwnerName) -> String {
    let full = name.full.as_deref().map(php_trim).filter(|full| !full.is_empty());
    build(&contact_lines(contacts), full, structured(name))
}

fn structured(name: &OwnerName) -> Option<[String; 5]> {
    let part = |value: &Option<String>| {
        value
            .as_deref()
            .map(php_trim)
            .filter(|part| !part.is_empty())
            .unwrap_or_default()
            .to_owned()
    };
    let components = [
        part(&name.family),
        part(&name.given),
        part(&name.additional),
        part(&name.prefix),
        part(&name.suffix),
    ];
    if components.iter().all(String::is_empty) {
        None
    } else {
        Some(components)
    }
}

/// The contact lines (`EMAIL;TYPE=work:…`, `item1.TEL:…` + `item1.X-ABLabel:…`).
pub fn contact_lines(contacts: &[Contact]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut group = 0;
    for contact in contacts {
        let Some(value) = contact.value.as_deref().filter(|value| !value.is_empty()) else {
            continue;
        };
        let (property, rendered) = match contact.contact_type() {
            ContactType::Email => ("EMAIL", text(value)),
            ContactType::Phone => ("TEL", text(value)),
            ContactType::Url => ("URL", uri(value)),
            ContactType::Address => ("ADR", format!(";;{};;;;", text(value))),
            ContactType::Social | ContactType::Custom => ("NOTE", text(value)),
        };
        let label = if property == "NOTE" {
            ""
        } else {
            php_trim(contact.label.as_deref().unwrap_or_default())
        };
        if label.is_empty() {
            lines.push(format!("{property}:{rendered}"));
            continue;
        }
        if let Some(token) = registered_type(property, label) {
            lines.push(format!("{property};TYPE={token}:{rendered}"));
            continue;
        }
        group += 1;
        lines.push(format!("item{group}.{property}:{rendered}"));
        lines.push(format!("item{group}.X-ABLabel:{}", text(label)));
    }
    lines
}

/// The card around `lines` (from [`contact_lines`]), headed with `full_name`, else the joined
/// `structured` parts (family, given, additional, prefix, suffix), else `Contact`.
pub fn build(lines: &[String], full_name: Option<&str>, structured: Option<[String; 5]>) -> String {
    let display = match (full_name, &structured) {
        (Some(full), _) if !php_trim(full).is_empty() => full.to_owned(),
        (_, Some(components)) => join_name(components),
        _ => DEFAULT_NAME.to_owned(),
    };
    let components = structured.unwrap_or_else(|| {
        [
            display.clone(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]
    });
    let name = components.iter().map(|part| text(part)).collect::<Vec<_>>().join(";");
    let mut card = vec![
        "BEGIN:VCARD".to_owned(),
        "VERSION:3.0".to_owned(),
        format!("N:{name}"),
        format!("FN:{}", text(&display)),
    ];
    card.extend(lines.iter().cloned());
    card.push("END:VCARD".to_owned());
    let folded: Vec<String> = card.iter().map(|line| fold(line)).collect();
    folded.join(CRLF) + CRLF
}

/// `prefix given additional family suffix`, the blank parts left out.
fn join_name(components: &[String; 5]) -> String {
    let [family, given, additional, prefix, suffix] = components;
    [prefix, given, additional, family, suffix]
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The label as a registered `TYPE` token of `property` (`mobile` reads as `cell`), if it is one.
fn registered_type(property: &str, label: &str) -> Option<String> {
    let token = label.to_ascii_lowercase();
    let token = if token == "mobile" { "cell".to_owned() } else { token };
    let registered: &[&str] = match property {
        "ADR" => &ADR_TYPES,
        "TEL" => &TEL_TYPES,
        "EMAIL" => &EMAIL_TYPES,
        _ => &[],
    };
    registered.contains(&token.as_str()).then_some(token)
}

static LINE_BREAKS: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used)] // A literal pattern.
    Regex::new(r"\r\n?").expect("valid pattern")
});

/// A text value: line breaks as `\n`, control characters (but the tab) dropped, and `\`, `,`
/// and `;` escaped.
fn text(value: &str) -> String {
    let value = LINE_BREAKS.replace_all(value, "\n");
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => escaped.push_str("\\\\"),
            ',' => escaped.push_str("\\,"),
            ';' => escaped.push_str("\\;"),
            '\n' => escaped.push_str("\\n"),
            '\u{00}'..='\u{08}' | '\u{0B}'..='\u{1F}' | '\u{7F}' => {}
            other => escaped.push(other),
        }
    }
    escaped
}

/// A URI value: control characters dropped, nothing escaped.
fn uri(value: &str) -> String {
    value
        .chars()
        .filter(|c| !matches!(c, '\u{00}'..='\u{1F}' | '\u{7F}'))
        .collect()
}

/// Folds a line longer than 75 octets: continuation lines start with a space, which counts
/// toward their 75.
fn fold(line: &str) -> String {
    if line.len() <= 75 {
        return line.to_owned();
    }
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut limit = 75;
    for c in line.chars() {
        if current.len() + c.len_utf8() > limit {
            chunks.push(std::mem::take(&mut current));
            limit = 74;
        }
        current.push(c);
    }
    chunks.push(current);
    chunks.join("\r\n ")
}
