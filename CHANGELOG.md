# Changelog

All notable changes to `contacts-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`) and the 0.2 roundly crates (toolkit,
  addresses, connections, crypto).
- **Breaking:** `keys::OwnerKey` (the `ulid-keys` feature) is `laravel::str::Ulid` instead of the
  toolkit's removed `LowerUlid`. Owner keys still bind, store and print lower case, read all upper
  or all lower case, and a mixed-case spelling is still refused (`UnsupportedKey`).

## 0.1.0 - 2026-12-16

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
- UUID and ULID owner keys (PHP `contacts.key_type`): the `uuid-keys` / `ulid-keys` features store
  `owner_id` as a `uuid` / `char(26)` column; `CONTACTS_KEY_TYPE` must name the build's type.
- Every error of the package's own is translated (en, sk), including the primary and relationship
  conflicts, not-found and unsupported owner keys.
- `RefKey` and `async_trait` are re-exported next to `ModelRef`.
- CI runs the doctests, and the UUID/ULID builds on SQLite and PostgreSQL.

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`); migrations take 0.3's `Transaction`.
- With `ulid-keys`, `OwnerKey` is the toolkit's `LowerUlid`: `owner_id` is bound and stored lower case, as
  PHP's `HasUlids` writes it, so rows the PHP twin wrote match on PostgreSQL and SQLite. An owner key reads in
  either case (never mixed) and names the same owner.
- `contacts()` returns an error outside a running application instead of panicking.
- Owner keys are read only in their canonical form: `"05"`, `"+5"` and `" 5"` name no owner (PHP
  compares the keys as strings).

### Fixed

- `ContactBook::update/delete/set_primary` check the stored row's owner too, so a stale or
  hand-built `Contact` naming this owner can't change another owner's row.
- The model's own `delete()` (a permanent delete) takes the contact's structured addresses and
  relationship edges with it, as `force_delete` does, instead of leaving them orphaned.
- The one-primary-per-kind migration reads UUID and ULID owner keys when it demotes duplicate
  primaries in an existing table (it decoded `owner_id` as an integer).
- `ContactDeleted` is documented as the soft delete's event, as in PHP: a permanent delete fires
  the framework's `Deleted<Contact>`.
