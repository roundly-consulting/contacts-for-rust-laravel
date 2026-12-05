# Changelog

All notable changes to `contacts-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- The Rust twin of `contacts-for-laravel` 2.1.0, on the same `contacts` table: emails, phones,
  URLs, addresses, social handles and registered custom kinds on any model, or on none.
- Values normalised and validated per kind with PHP's exact verdicts (RFC email parsing, Laravel's
  URL pattern, E.164 phones with `CONTACTS_DEFAULT_COUNTRY_CODE`), pinned by PHP's fixtures.
- One primary per owner and kind (group locks + a partial unique index), ordered positions, sync
  of a kind to a list, soft deletes that trash, restore and force-delete the contact's structured
  addresses and relationship edges with it.
- Verification by numeric code or hex token, stored as a bcrypt hash, with an expiry and a shared
  wrong-guess budget.
- Relationships between contacts (`relate_to`, `relations_of_kind`), contacts shared between
  owners, vCard 3.0 export, notification routes, validation rules, events, a fake and test
  assertions.

### Fixed

- `ContactBook::update/delete/set_primary` check the stored row's owner too, so a stale or
  hand-built `Contact` naming this owner can't change another owner's row.
