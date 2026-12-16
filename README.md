<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/contacts-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=contacts-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/contacts-for-rust-laravel/main/art/hero.png" alt="Contacts for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/contacts-for-rust-laravel"><img src="https://img.shields.io/crates/v/contacts-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/contacts-for-rust-laravel"><img src="https://img.shields.io/docsrs/contacts-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/contacts-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/contacts-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/contacts-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/contacts-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=contacts-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Contacts for Rust Laravel

Emails, phone numbers, websites, addresses and your own contact kinds on any Laravel Rust model:
normalised and validated, one primary per kind, verified by code or token, related to each other
and exported as vCards. The Rust twin of
[contacts-for-laravel](https://github.com/roundly-consulting/contacts-for-laravel), on the same
table.

## Installation

Requires Rust 1.99 and Laravel Rust 0.3. Contacts build on
[addresses-for-rust-laravel](https://github.com/roundly-consulting/addresses-for-rust-laravel)
and [connections-for-rust-laravel](https://github.com/roundly-consulting/connections-for-rust-laravel).

```bash
cargo add contacts-for-rust-laravel
cargo add addresses-for-rust-laravel   # its provider
cargo add connections-for-rust-laravel   # its provider
```

The crate's `sqlite`, `postgres` and `mysql` features are for its standalone builds, tests and
docs.rs only: your app's own `laravel-rust` driver feature (`database-postgres`, `database-mysql` or
`database-sqlite`) completes the build. Owners with UUID or ULID keys: enable the crate's
`uuid-keys` or `ulid-keys` feature in your `Cargo.toml`.

```rust
Application::configure().with_providers(|providers| {
    providers.add(AddressesServiceProvider);
    providers.add(ConnectionsServiceProvider);
    providers.add(ContactsServiceProvider);
});
```

## Usage

```rust
use contacts_for_rust_laravel::{ContactData, HasContacts, OwnerName, contacts};

impl HasContacts for Company {}

// Values are normalised and validated; the first contact of a kind becomes its primary.
let mut email = contacts()
    .await?
    .add(&company.contact_owner(), ContactData::email(" Office@Acme.test ").label("Work"))
    .await?;
company.add_phone("+421 900 123 456", Some("Mobile"), false).await?;

assert_eq!(email.value.as_deref(), Some("office@acme.test"));
assert!(company.primary_email().await?.is_some_and(|primary| primary.id == email.id));

// Verify the address: deliver the code from a `ContactVerificationRequested` listener.
let code = email.request_verification().await?;
let verified = email.confirm_verification(code.expose()).await?;
assert!(verified.is_verified());

// One vCard of the company's contacts.
let card = company.contacts_vcard(&OwnerName::full("Acme")).await?;
assert!(card.contains("EMAIL;TYPE=work:office@acme.test"));
```

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/contacts-for-rust-laravel](https://roundly-consulting.com/open-source/docs/contacts-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=contacts-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=contacts-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=contacts-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
