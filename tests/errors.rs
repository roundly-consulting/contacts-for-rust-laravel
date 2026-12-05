//! Errors and settings values: messages, statuses, wrapped errors and parsing (PHP
//! `InvalidContactValueTest`, `ConfigTest`).

mod common;

use addresses_for_rust_laravel::AddressesError;
use connections_for_rust_laravel::ConnectionsError;
use contacts_for_rust_laravel::config::Bounded;
use contacts_for_rust_laravel::{ContactsError, CountryCode, RelationshipKinds, VerificationStyle};
use laravel::testing::prelude::*;

// `#[laravel::test]` runs async functions.
#[allow(clippy::unused_async)]
#[laravel::test(app = common::create)]
async fn every_error_has_a_status_and_names_no_value(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let cases = [
        (
            ContactsError::InvalidValue {
                kind: "email".to_owned(),
            },
            422,
        ),
        (ContactsError::StructuredAddressOnKind { kind: "url".to_owned() }, 422),
        (ContactsError::InvalidVerificationToken, 422),
        (ContactsError::VerificationExpired, 422),
        (ContactsError::VerificationAttemptsExceeded, 429),
        (ContactsError::NotOwned, 403),
        (ContactsError::PrimaryRequiresOwner, 409),
        (ContactsError::PrimaryTrashed, 409),
        (ContactsError::UnknownRelationshipKind("enemy_of".to_owned()), 422),
        (ContactsError::RelatedToSelf, 422),
        (ContactsError::NotFound(7), 404),
    ];
    for (error, status) in cases {
        assert_ne!(error.to_string(), "");
        assert_eq!(laravel::Error::from(error).status().as_u16(), status);
    }
    assert_eq!(
        ContactsError::VerificationExpired.to_string(),
        "The verification token has expired."
    );
    assert_eq!(
        ContactsError::UnknownRelationshipKind("enemy_of".to_owned()).to_string(),
        "Unknown relationship kind [enemy_of]."
    );
    assert!(ContactsError::VerificationAttemptsExceeded.is_invalid_token());
    assert!(!ContactsError::VerificationExpired.is_invalid_token());
    assert!(
        ContactsError::UnsupportedKey("company #x".to_owned())
            .to_string()
            .contains("company #x")
    );
    assert_eq!(ContactsError::InvalidConfiguration("bad".to_owned()).to_string(), "bad");
    Ok(())
}

// `#[laravel::test]` runs async functions.
#[allow(clippy::unused_async)]
#[laravel::test(app = common::create)]
async fn wrapped_errors_come_back_as_they_were(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let lifted = ContactsError::lift(laravel::Error::from(ContactsError::NotOwned));
    assert!(matches!(lifted, ContactsError::NotOwned));
    let addresses = ContactsError::lift(laravel::Error::from(AddressesError::Ownership));
    assert!(matches!(addresses, ContactsError::Addresses(AddressesError::Ownership)));
    assert!(matches!(
        ContactsError::from(AddressesError::Ownership),
        ContactsError::Addresses(AddressesError::Ownership)
    ));
    let framework = ContactsError::from(AddressesError::Framework(laravel::Error::msg("down")));
    assert!(matches!(framework, ContactsError::Framework(_)));
    assert_eq!(framework.to_string(), "down");
    let connection = ConnectionsError::Framework(laravel::Error::msg("gone"));
    assert!(matches!(ContactsError::from(connection), ContactsError::Framework(_)));
    let lifted = ContactsError::lift(laravel::Error::from(ConnectionsError::MissingConnectable));
    assert!(matches!(lifted, ContactsError::Connections(_)));
    assert!(matches!(
        ContactsError::from(ConnectionsError::MissingConnectable),
        ContactsError::Connections(_)
    ));
    Ok(())
}

#[test]
fn settings_values_parse_and_print() {
    assert_eq!("".parse::<Bounded<1, 10, 4>>().map(Bounded::get), Ok(4));
    assert_eq!(" 7 ".parse::<Bounded<1, 10, 4>>().map(Bounded::get), Ok(7));
    assert!("11".parse::<Bounded<1, 10, 4>>().is_err());
    assert!("x".parse::<Bounded<1, 10, 4>>().is_err());
    assert!(Bounded::<1, 10, 4>::new(0).is_err());
    assert_eq!(Bounded::<1, 10, 4>::default().to_string(), "4");
    assert_eq!(Bounded::<1, 10, 4>::from("9").get(), 9);
    assert!(std::panic::catch_unwind(|| Bounded::<1, 10, 4>::from("0")).is_err());
    assert_eq!(VerificationStyle::from("token"), VerificationStyle::Token);
    assert_eq!(VerificationStyle::Code.to_string(), "code");
    assert!("Token".parse::<VerificationStyle>().is_err());
    assert!(std::panic::catch_unwind(|| VerificationStyle::from("sms")).is_err());
    assert_eq!(CountryCode::none().digits(), None);
    assert_eq!(CountryCode::from("+1-264").to_string(), "1264");
    assert_eq!("".parse::<CountryCode>(), Ok(CountryCode::none()));
    assert!(std::panic::catch_unwind(|| CountryCode::from("SK")).is_err());
    let kinds: RelationshipKinds = "spouse_of = Spouse , works_at,"
        .parse()
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(kinds.entries().len(), 2);
    assert_eq!(kinds.entries()[0], ("spouse_of".to_owned(), Some("Spouse".to_owned())));
    assert!(
        "".parse::<RelationshipKinds>()
            .is_ok_and(|kinds| kinds.entries().is_empty())
    );
    assert!(std::panic::catch_unwind(|| RelationshipKinds::from("=x")).is_err());
}

/// Whether the variant's message comes from `contacts::errors.*`. Exhaustive, so a new variant
/// has to decide here.
fn is_translated(error: &ContactsError) -> bool {
    match error {
        ContactsError::InvalidValue { .. }
        | ContactsError::StructuredAddressOnKind { .. }
        | ContactsError::InvalidVerificationToken
        | ContactsError::VerificationExpired
        | ContactsError::VerificationAttemptsExceeded
        | ContactsError::NotOwned
        | ContactsError::PrimaryRequiresOwner
        | ContactsError::PrimaryTrashed
        | ContactsError::UnknownRelationshipKind(_)
        | ContactsError::RelatedToSelf
        | ContactsError::NotFound(_)
        | ContactsError::UnsupportedKey(_) => true,
        // A boot-time setting check (PHP's InvalidConfigurationException is English too) and the
        // wrapped errors, which carry their own crate's translated message.
        ContactsError::InvalidConfiguration(_)
        | ContactsError::Addresses(_)
        | ContactsError::Connections(_)
        | ContactsError::Framework(_) => false,
    }
}

// `#[laravel::test]` runs async functions.
#[allow(clippy::unused_async)]
#[laravel::test(app = common::create)]
async fn every_error_reads_in_the_app_locale(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let errors = [
        ContactsError::InvalidValue {
            kind: "email".to_owned(),
        },
        ContactsError::StructuredAddressOnKind { kind: "url".to_owned() },
        ContactsError::InvalidVerificationToken,
        ContactsError::VerificationExpired,
        ContactsError::VerificationAttemptsExceeded,
        ContactsError::NotOwned,
        ContactsError::PrimaryRequiresOwner,
        ContactsError::PrimaryTrashed,
        ContactsError::UnknownRelationshipKind("enemy_of".to_owned()),
        ContactsError::RelatedToSelf,
        ContactsError::NotFound(7),
        ContactsError::UnsupportedKey("company #x".to_owned()),
    ];
    let english: Vec<String> = errors.iter().map(ToString::to_string).collect();
    package_toolkit_for_rust_laravel::locale::set("sk");
    for (error, english) in errors.iter().zip(&english) {
        assert!(is_translated(error));
        let slovak = error.to_string();
        assert!(!slovak.contains("::errors."), "{slovak}");
        assert_ne!(&slovak, english, "{error:?} is not translated");
    }
    assert_eq!(
        ContactsError::PrimaryTrashed.to_string(),
        "Odstránený kontakt nemôže byť primárny."
    );
    assert_eq!(
        ContactsError::UnknownRelationshipKind("enemy_of".to_owned()).to_string(),
        "Neznámy druh vzťahu [enemy_of]."
    );
    assert!(!is_translated(&ContactsError::InvalidConfiguration("bad".to_owned())));
    Ok(())
}
