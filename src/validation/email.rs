//! Laravel's `email` rule (no parameters): at most 254 bytes, no line breaks, and egulias'
//! `RFCValidation` (email-validator 4.x). The lexer and the local-part, quoted-string, comment,
//! folding-white-space, domain and domain-literal parsers are ported line for line; their
//! warnings are left out, because `RFCValidation` only fails on errors.

use std::sync::LazyLock;

use regex::Regex;

/// The most bytes Laravel's rule accepts.
const MAX_BYTES: usize = 254;

/// The longest domain egulias accepts.
const DOMAIN_MAX_LENGTH: usize = 253;

/// The longest domain label.
const LABEL_MAX_LENGTH: usize = 63;

/// Whether `value` is an email address to Laravel's `email` rule.
pub fn is_valid(value: &str) -> bool {
    if value.len() > MAX_BYTES || value.contains(['\r', '\n']) {
        return false;
    }
    rfc_valid(value)
}

/// Egulias' `RFCValidation` alone.
pub fn rfc_valid(value: &str) -> bool {
    let mut lexer = Lexer::new(value);
    if lexer.has_invalid_tokens {
        return false;
    }
    // `hasAtToken()`: an address can't start with `@`.
    lexer.move_next();
    lexer.move_next();
    if lexer.current_is(Kind::At) {
        return false;
    }
    local_part(&mut lexer) && domain_part(&mut lexer)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Empty,
    Nul,
    HTab,
    Lf,
    Cr,
    Sp,
    Exclamation,
    DQuote,
    NumberSign,
    Dollar,
    Percentage,
    Ampersand,
    SQuote,
    OpenParenthesis,
    CloseParenthesis,
    Asterisk,
    Plus,
    Comma,
    Hyphen,
    Dot,
    Slash,
    Colon,
    Semicolon,
    LowerThan,
    Equal,
    GreaterThan,
    QuestionMark,
    At,
    OpenBracket,
    Backslash,
    CloseBracket,
    Caret,
    Underscore,
    Backtick,
    OpenCurlyBraces,
    Pipe,
    CloseCurlyBraces,
    Tilde,
    InvertQuestionMark,
    InvertExclamation,
    Generic,
    Ipv6Tag,
    Invalid,
    Crlf,
    DoubleColon,
}

/// A token made only of symbols and control characters (`[^\p{S}\p{C}\p{Cc}]+` doesn't match).
static INVALID_CHARS: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::expect_used)] // A literal pattern.
    Regex::new(r"^[\p{S}\p{C}]+$").expect("valid pattern")
});

/// The lexer's `charValue` map, then `C_NUL`, `INVALID` or `GENERIC`.
fn kind_of(value: &str) -> Kind {
    let kind = match value {
        "{" => Kind::OpenCurlyBraces,
        "}" => Kind::CloseCurlyBraces,
        "(" => Kind::OpenParenthesis,
        ")" => Kind::CloseParenthesis,
        "<" => Kind::LowerThan,
        ">" => Kind::GreaterThan,
        "[" => Kind::OpenBracket,
        "]" => Kind::CloseBracket,
        ":" => Kind::Colon,
        ";" => Kind::Semicolon,
        "@" => Kind::At,
        "\\" => Kind::Backslash,
        "/" => Kind::Slash,
        "," => Kind::Comma,
        "." => Kind::Dot,
        "'" => Kind::SQuote,
        "`" => Kind::Backtick,
        "\"" => Kind::DQuote,
        "-" => Kind::Hyphen,
        "::" => Kind::DoubleColon,
        " " => Kind::Sp,
        "\t" => Kind::HTab,
        "\r" => Kind::Cr,
        "\n" => Kind::Lf,
        "\r\n" => Kind::Crlf,
        "IPv6" => Kind::Ipv6Tag,
        "" => Kind::Empty,
        "*" => Kind::Asterisk,
        "!" => Kind::Exclamation,
        "&" => Kind::Ampersand,
        "^" => Kind::Caret,
        "$" => Kind::Dollar,
        "%" => Kind::Percentage,
        "~" => Kind::Tilde,
        "|" => Kind::Pipe,
        "_" => Kind::Underscore,
        "=" => Kind::Equal,
        "+" => Kind::Plus,
        "¿" => Kind::InvertQuestionMark,
        "?" => Kind::QuestionMark,
        "#" => Kind::NumberSign,
        "¡" => Kind::InvertExclamation,
        "\0" => Kind::Nul,
        _ => Kind::Generic,
    };
    if kind == Kind::Generic && INVALID_CHARS.is_match(value) {
        Kind::Invalid
    } else {
        kind
    }
}

/// `[a-zA-Z]` under PCRE's caseless Unicode matching: the Kelvin sign and the long s fold
/// into it.
fn is_alpha(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '\u{212A}' || c == '\u{017F}'
}

/// Splits the input the way the lexer's `preg_split` does: at each position the first of
/// `[a-zA-Z]+[46]?`, `[^\x00-\x7F]`, `[0-9]+`, `\r\n`, `::`, `\s`, `.` that matches.
fn scan(input: &str) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let start = at;
        let c = chars[at];
        if is_alpha(c) {
            while at < chars.len() && is_alpha(chars[at]) {
                at += 1;
            }
            if at < chars.len() && matches!(chars[at], '4' | '6') {
                at += 1;
            }
        } else if !c.is_ascii() {
            at += 1;
        } else if c.is_ascii_digit() {
            while at < chars.len() && chars[at].is_ascii_digit() {
                at += 1;
            }
        } else if (c == '\r' && chars.get(at + 1) == Some(&'\n')) || (c == ':' && chars.get(at + 1) == Some(&':')) {
            at += 2;
        } else {
            at += 1;
        }
        tokens.push(chars[start..at].iter().collect());
    }
    tokens
}

#[derive(Debug, Clone)]
struct Token {
    value: String,
    kind: Kind,
}

/// A token slot: the null token (`S_EMPTY`, `''`) or a scanned token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Null,
    At(usize),
}

/// Doctrine's `AbstractLexer` with egulias' `EmailLexer` on top.
#[derive(Debug, Clone)]
struct Lexer {
    tokens: Vec<Token>,
    position: usize,
    lookahead: Option<usize>,
    current: Slot,
    previous: Slot,
    has_invalid_tokens: bool,
    recording: bool,
    accumulator: String,
}

impl Lexer {
    fn new(input: &str) -> Self {
        let tokens: Vec<Token> = scan(input)
            .into_iter()
            .map(|value| Token {
                kind: kind_of(&value),
                value,
            })
            .collect();
        let has_invalid_tokens = tokens.iter().any(|token| token.kind == Kind::Invalid);
        Self {
            tokens,
            position: 0,
            lookahead: None,
            current: Slot::Null,
            previous: Slot::Null,
            has_invalid_tokens,
            recording: false,
            accumulator: String::new(),
        }
    }

    fn kind(&self, slot: Slot) -> Kind {
        match slot {
            Slot::Null => Kind::Empty,
            Slot::At(index) => self.tokens[index].kind,
        }
    }

    fn value(&self, slot: Slot) -> &str {
        match slot {
            Slot::Null => "",
            Slot::At(index) => &self.tokens[index].value,
        }
    }

    fn current_is(&self, kind: Kind) -> bool {
        self.kind(self.current) == kind
    }

    fn previous_is(&self, kind: Kind) -> bool {
        self.kind(self.previous) == kind
    }

    fn next_is(&self, kind: Kind) -> bool {
        self.lookahead.is_some_and(|index| self.tokens[index].kind == kind)
    }

    fn next_is_any(&self, kinds: &[Kind]) -> bool {
        self.lookahead
            .is_some_and(|index| kinds.contains(&self.tokens[index].kind))
    }

    /// `EmailLexer::moveNext()`: shifts current to previous and the lookahead to current.
    fn move_next(&mut self) -> bool {
        if self.recording && self.previous == Slot::Null {
            let value = self.value(self.current).to_owned();
            self.accumulator.push_str(&value);
        }
        self.previous = self.current;
        self.current = self.lookahead.map_or(Slot::Null, Slot::At);
        self.lookahead = if self.position < self.tokens.len() {
            self.position += 1;
            Some(self.position - 1)
        } else {
            None
        };
        if self.recording {
            let value = self.value(self.current).to_owned();
            self.accumulator.push_str(&value);
        }
        self.lookahead.is_some()
    }

    /// `find()`: whether a token of `kind` lies ahead, without moving.
    fn find(&self, kind: Kind) -> bool {
        let mut search = self.clone();
        while search.lookahead.is_some() && !search.next_is(kind) {
            search.move_next();
        }
        search.lookahead.is_some()
    }

    fn start_recording(&mut self) {
        self.accumulator.clear();
        self.recording = true;
    }

    /// `PartParser::escaped()`.
    fn escaped(&self) -> bool {
        self.previous_is(Kind::Backslash) && !self.current_is(Kind::Generic)
    }
}

/// `LocalPart::parse()`.
fn local_part(lexer: &mut Lexer) -> bool {
    const INVALID: [Kind; 8] = [
        Kind::Comma,
        Kind::CloseBracket,
        Kind::OpenBracket,
        Kind::GreaterThan,
        Kind::LowerThan,
        Kind::Colon,
        Kind::Semicolon,
        Kind::Invalid,
    ];
    lexer.start_recording();
    while !lexer.current_is(Kind::At) && !lexer.current_is(Kind::Empty) {
        if lexer.current_is(Kind::Dot) && lexer.previous_is(Kind::Empty) {
            return false;
        }
        if lexer.current_is(Kind::DQuote) && !double_quote(lexer) {
            return false;
        }
        if (lexer.current_is(Kind::OpenParenthesis) || lexer.current_is(Kind::CloseParenthesis))
            && !comment(lexer, Strategy::Local)
        {
            return false;
        }
        if lexer.current_is(Kind::Dot) && (lexer.next_is(Kind::Dot) || lexer.next_is(Kind::At)) {
            return false;
        }
        if lexer.current_is(Kind::Backslash) && lexer.next_is(Kind::Generic) {
            return false;
        }
        if INVALID.contains(&lexer.kind(lexer.current)) {
            return false;
        }
        if !folding_white_space(lexer) {
            return false;
        }
        lexer.move_next();
    }
    lexer.recording = false;
    true
}

/// `DoubleQuote::checkDQUOTE()`.
fn check_dquote(lexer: &Lexer) -> bool {
    if lexer.next_is(Kind::Generic) && lexer.previous_is(Kind::Generic) {
        return false;
    }
    lexer.find(Kind::DQuote)
}

/// `DoubleQuote::parse()`.
fn double_quote(lexer: &mut Lexer) -> bool {
    if !check_dquote(lexer) {
        return false;
    }
    lexer.move_next();
    while !lexer.current_is(Kind::DQuote) && !lexer.current_is(Kind::Empty) {
        if lexer.current_is(Kind::Backslash) && lexer.next_is(Kind::DQuote) {
            lexer.move_next();
        }
        lexer.move_next();
        if !lexer.escaped() && matches!(lexer.kind(lexer.current), Kind::Nul | Kind::HTab | Kind::Cr | Kind::Lf) {
            return false;
        }
    }
    let previous_is_backslash = lexer.previous_is(Kind::Backslash);
    if previous_is_backslash && !check_dquote(lexer) {
        return false;
    }
    lexer.next_is(Kind::At) || previous_is_backslash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strategy {
    Local,
    Domain,
}

/// `Comment::parse()` with its local or domain strategy.
fn comment(lexer: &mut Lexer, strategy: Strategy) -> bool {
    let mut opened: i64 = 0;
    if lexer.current_is(Kind::OpenParenthesis) {
        opened += 1;
        if !lexer.find(Kind::CloseParenthesis) {
            return false;
        }
    }
    if lexer.current_is(Kind::CloseParenthesis) {
        return false;
    }
    let mut more = true;
    loop {
        let carry_on = match strategy {
            Strategy::Local => !lexer.next_is(Kind::At),
            Strategy::Domain => !(opened == 0 && lexer.next_is(Kind::Dot)),
        };
        if !(carry_on && more) {
            break;
        }
        if lexer.next_is(Kind::OpenParenthesis) {
            opened += 1;
        }
        if lexer.next_is(Kind::CloseParenthesis) {
            opened -= 1;
        }
        more = lexer.move_next();
    }
    if opened != 0 {
        return false;
    }
    match strategy {
        Strategy::Local => lexer.next_is(Kind::At),
        Strategy::Domain => lexer.next_is(Kind::Dot),
    }
}

/// `FoldingWhiteSpace::parse()`.
fn folding_white_space(lexer: &Lexer) -> bool {
    let is_fws = !lexer.escaped()
        && matches!(
            lexer.kind(lexer.current),
            Kind::Sp | Kind::HTab | Kind::Cr | Kind::Lf | Kind::Crlf
        );
    if !is_fws {
        return true;
    }
    if lexer.current_is(Kind::Crlf) && !lexer.next_is_any(&[Kind::Sp, Kind::HTab]) {
        return false;
    }
    if lexer.current_is(Kind::Cr) {
        return false;
    }
    if lexer.next_is(Kind::Generic) && !lexer.previous_is(Kind::At) {
        return false;
    }
    !(lexer.current_is(Kind::Lf) || lexer.current_is(Kind::Nul))
}

/// `DomainPart::parse()`.
fn domain_part(lexer: &mut Lexer) -> bool {
    lexer.start_recording();
    lexer.move_next();
    if lexer.current_is(Kind::Dot) || lexer.current_is(Kind::Hyphen) {
        return false;
    }
    if lexer.current_is(Kind::Empty) || (lexer.current_is(Kind::Sp) && !lexer.next_is(Kind::Generic)) {
        return false;
    }
    if lexer.current_is(Kind::At) {
        return false;
    }
    if !domain_labels(lexer) {
        return false;
    }
    if lexer.previous_is(Kind::Dot) || lexer.previous_is(Kind::Hyphen) || lexer.current_is(Kind::Sp) {
        return false;
    }
    lexer.recording = false;
    lexer.accumulator.len() <= DOMAIN_MAX_LENGTH
}

/// `DomainPart::doParseDomainPart()`.
fn domain_labels(lexer: &mut Lexer) -> bool {
    let mut has_comments = false;
    let mut label = String::new();
    loop {
        if matches!(lexer.kind(lexer.current), Kind::Backslash | Kind::Slash) {
            return false;
        }
        if lexer.current_is(Kind::OpenParenthesis) || lexer.current_is(Kind::CloseParenthesis) {
            has_comments = true;
            if !comment(lexer, Strategy::Domain) {
                return false;
            }
        }
        if lexer.current_is(Kind::Dot) && lexer.next_is(Kind::Dot) {
            return false;
        }
        if lexer.current_is(Kind::OpenBracket) {
            if !lexer.find(Kind::CloseBracket) || !domain_literal(lexer) {
                return false;
            }
            lexer.move_next();
            return lexer.current_is(Kind::Empty);
        }
        if lexer.current_is(Kind::Dot) {
            if label_too_long(&label) {
                return false;
            }
            label.clear();
        }
        label.push_str(lexer.value(lexer.current));
        if !folding_white_space(lexer) {
            return false;
        }
        if lexer.current_is(Kind::Hyphen) && lexer.next_is(Kind::Dot) {
            return false;
        }
        if lexer.current_is(Kind::Backslash) && lexer.next_is(Kind::Generic) {
            return false;
        }
        let valid = match lexer.kind(lexer.current) {
            Kind::Generic | Kind::Hyphen | Kind::Dot => true,
            Kind::OpenParenthesis | Kind::CloseParenthesis => has_comments,
            _ => false,
        };
        if !valid {
            return false;
        }
        lexer.move_next();
        if lexer.current_is(Kind::Empty) {
            break;
        }
    }
    !label_too_long(&label)
}

/// `DomainLiteral::parse()`: only its errors (everything else there is a warning).
fn domain_literal(lexer: &mut Lexer) -> bool {
    loop {
        if lexer.current_is(Kind::Nul) || lexer.next_is(Kind::OpenBracket) || lexer.next_is(Kind::Cr) {
            return false;
        }
        if lexer.current_is(Kind::Backslash) {
            return false;
        }
        if lexer.current_is(Kind::CloseBracket) || !lexer.move_next() {
            return true;
        }
    }
}

/// `DomainPart::isLabelTooLong()`: the label (with its leading dot) in bytes, or, when it holds
/// non-ASCII characters, any of its labels once converted to punycode (ICU's UTS #46).
fn label_too_long(label: &str) -> bool {
    if label.is_ascii() {
        return label.len() > LABEL_MAX_LENGTH;
    }
    label.split('.').any(|part| ascii_length(part) > LABEL_MAX_LENGTH)
}

fn ascii_length(label: &str) -> usize {
    if label.is_ascii() {
        return label.len();
    }
    let mapped = idna::domain_to_ascii(label).ok().filter(|ascii| !ascii.contains('.'));
    if let Some(ascii) = mapped {
        return ascii.len();
    }
    let lower = label.to_lowercase();
    idna::punycode::encode_str(&lower).map_or(usize::MAX, |encoded| encoded.len() + 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lexer_splits_like_preg_split() {
        assert_eq!(
            scan("IPv6:a4b::1\r\n€"),
            ["IPv6", ":", "a4", "b", "::", "1", "\r\n", "€"]
        );
        assert_eq!(kind_of("€"), Kind::Invalid);
        assert_eq!(kind_of("ü"), Kind::Generic);
    }

    #[test]
    fn plain_addresses_pass() {
        assert!(is_valid("jane@example.com"));
        assert!(!is_valid("jane@example..com"));
    }
}
