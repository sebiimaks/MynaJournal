# Dependency security checks

The `Dependency security` workflow checks the locked dependency graph against
the current RustSec database weekly and on demand. It also runs on pull requests
and pushes to `main` that change Cargo manifests, lockfiles, Cargo configuration,
vendored dependencies, advisory exceptions, audit scripts or the workflow itself.
CI verifies the SHA-256 digest of the pinned RustSec binary before extracting it.
When updating `cargo-audit`, update both the version and digest in
[`security.yml`](../.github/workflows/security.yml).

Weekly and manual runs also check every locked crates.io version against the
[live sparse index](https://doc.rust-lang.org/cargo/reference/registry-index.html#index-files),
including dependencies for optional features and other platforms. These checks
run only in development and CI. The journal app adds no network activity.

The 9 November 2026 SQLite update addresses
[RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html)
with `libsqlite3-sys` 0.39.1 and bundled SQLite 3.54.1. SQLx 0.8.6's driver is
vendored with a dependency/feature patch to retain Rust 1.92 support; its Rust
source is unchanged. See [the patch record](../vendor/sqlx-sqlite/MYNA-PATCH.md).
The SQLite integration tests check the linked runtime's patched version, and
the notice check verifies the vendored source and licence inventory. This
advisory has no exception in the security policy.

The 29 November 2026 update addresses three further advisories with patched
dependencies, without adding exceptions for them:

- `libz-sys` 1.1.33 addresses the bundled zlib heap overflow in
  [RUSTSEC-2026-0544](https://rustsec.org/advisories/RUSTSEC-2026-0544.html).
- `url` 2.5.9 addresses nested `blob:` URL origin recursion in
  [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592.html).
- `rustix` 1.1.6 addresses the extended-attribute buffer unsoundness in
  [RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486.html).
  The separately locked 0.38 series is unaffected.

To run both checks locally, use Python 3.11 or newer and `cargo-audit` 0.22.2.

```sh
cargo fetch --locked
python3 scripts/test-audit-dependencies.py
python3 scripts/audit-dependencies.py
python3 scripts/test-check-yanked.py
python3 scripts/check-yanked.py
```

An existing database checkout can be supplied with
`--database /path/to/advisory-db --no-fetch`. Refresh that checkout before treating
the result as a current security review.

The separate yanked-version check always requests fresh registry data.
It fails if a locked version has been withdrawn, if the index cannot be read,
or if a version, checksum or withdrawal status cannot be verified. RustSec
exceptions do not apply. The 15 December 2026 refresh replaced five withdrawn
versions with `clipboard-win` 5.4.3, `pin-project-lite` 0.2.19 and `serde`,
`serde_core` and `serde_derive` 1.0.230.

The 10 December 2026 update patches two locked dependencies without adding or
extending security exceptions:

- `p521` 0.14.1 addresses
  [RUSTSEC-2026-0662](https://rustsec.org/advisories/RUSTSEC-2026-0662.html).
  The application's dependency path uses P-521 through `age`/`age-core` and
  `hpke`; it does not enable P-521 ECDSA. The patch retains the existing encrypted
  note and journal formats.
- `serde_json` 1.0.157 addresses
  [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
  [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) and
  [RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html).

Both patched versions support the application's Rust 1.92 minimum. The locked
crate archives and their licence notices are reviewed with the update.

## Crypto and date-library migration — 3 December 2026

The application now uses `age` 0.13.0 with its explicit `armor` and `legacy`
features. Existing scrypt-protected notes, wrapped journal keys, and X25519
journal records keep their established formats and password work factors.
Legacy X25519 construction is isolated in documented compatibility helpers;
upstream `age` continues to perform encryption and decryption.

The resolved graph replaces `curve25519-dalek` 4.1.3 with **5.1.0** and
`crypto-bigint` 0.5.5 with **0.7.11**, addressing
[`RUSTSEC-2026-0620`](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) and
[`RUSTSEC-2026-0387`](https://rustsec.org/advisories/RUSTSEC-2026-0387.html).
The exceptions for both older versions have been removed.

Chrono and SQLx's Chrono integration have been removed. The app-owned
`backend::datetime` module uses `time` 0.3.55 for calendar arithmetic and
Jiff 1.1 for timezone rules. It preserves the existing journal date range,
leap-second representation, and zero/three/six/nine fractional-digit formatting.
Those serialized bytes are also part of encrypted-record authentication, so
preserving their spelling is required for existing journals to unlock.

SQLite continues to write the same textual dates and accepts the previous
text, Unix-integer, and Julian-real representations. JSON, File, VJOURNAL and
native encrypted payloads retain their existing layouts; no database schema or
saved-journal conversion is required. File creation offsets remain intact.
Local-time editing preserves daylight-saving gaps and overlaps, including
historical second-level offsets. For dates outside Jiff's civil range, the
adapter uses an equivalent Gregorian-cycle year: the initial timezone offset
in the distant past and the final recurring timezone rule in the future.
The supported stored date limits are unchanged.

The Chrono maintenance exception
([`RUSTSEC-2026-0543`](https://rustsec.org/advisories/RUSTSEC-2026-0543.html))
has been removed because Chrono no longer appears in the lockfile. These
migrations retain the application's Rust 1.92 minimum.

### Compatibility evidence

[`backend/tests/fixtures/age-0.12.1.json`](../backend/tests/fixtures/age-0.12.1.json)
contains synthetic ciphertext frozen from the previous implementation, with
its original wrapped key, note envelopes and authenticated journal records.
Regression tests decrypt those exact bytes, reseal notes, rotate the journal
password and re-encrypt records. Fractional precision, a leap second and an
expanded year are covered. An isolated reverse-compatibility check also
confirmed that `age` 0.12.1 reads newly generated `age` 0.13 data in the same
formats.

Backend tests cover legacy saved-date round trips across all four stores,
SQLite representations, and File creation offsets. Calendar tests cover both
clock formats, date limits, leap years, skipped days, ambiguous times and
half-hour daylight-saving transitions. Literal custom titles, including `%`
characters, retain their existing behavior.

## Post-quantum whole-journal encryption

Newly protected journals now use `age::pq` hybrid ML-KEM-768 + X25519 recipients
with a fresh journal identity. The existing scrypt password wrapping and record
HMAC authentication remain in place. Individual-note password encryption is
unchanged.

Legacy X25519 headers and records remain readable. The Security settings offer
an explicit upgrade that verifies the current password, creates a fresh PQ key,
and re-encrypts the entire journal through the staged, verified conversion path.
New header and record versions prevent older releases from treating PQ journals
as the legacy format. Password changes preserve the journal's current encryption
format and do not substitute for migration. Old ciphertext copies remain legacy.
See [the migration procedure](../JOURNAL-LOCKING.md#upgrading-older-encrypted-journals).

Conversion and recovery require a successful flush of the replacement store and
its directory before publishing the replacement key header. Version-3 cleanup
intents retain the expected live header and the filesystem identities of deletion
targets outside those targets. Recovery can resume partial deletion without
depending on an intact old-store checksum or an internal ownership marker that
cleanup has already removed. Older version-1/version-2 intents remain readable;
ownership and full-content checks must pass before authorizing their cleanup.
Regression tests cover interrupted cleanup and real directory-sync syscall
failures; run `python3 scripts/test-journal-durability.py` on macOS or Linux.

The reverse-compatibility evidence above applies to the retained legacy formats;
new PQ journal ciphertext requires MynaJournal 0.26.1 or newer.

## Remaining reviewed exceptions

`advisory-exceptions.json` records exact advisory IDs, package versions, warning
categories, reasons and expiry dates. New findings, changed versions, expired
decisions and obsolete exceptions fail the check. The script also checks the
normal/build graph with every application feature and target enabled.
An exception with `allowed_dependents` requires the exact reviewed set of direct
dependent packages and versions. Missing graph evidence, additional callers and
changed caller versions fail the check.

The 15 December 2026 review renewed two exact exceptions. Both **expire on
31 March 2027**. CI fails on that date if they remain in place.

- `rsa` 0.9.10
  ([`RUSTSEC-2023-0071`](https://rustsec.org/advisories/RUSTSEC-2023-0071.html))
  has one dependent in Cargo.lock. Optional
  [`sqlx-mysql` 0.8.6](https://docs.rs/crate/sqlx-mysql/0.8.6) requires RSA 0.9,
  which excludes the patched 0.10 series. A trial resolution disabled default
  SQLx features and kept only `runtime-tokio`, `sqlite`, `macros` and `migrate`.
  Cargo still locked both `sqlx-mysql` and `rsa`, so the SQLx features are
  unchanged. SSH recipients and MySQL remain disabled. CI fails if `rsa`
  appears in the normal/build graph.
- `basic-toml` 0.1.10
  ([`RUSTSEC-2026-0374`](https://rustsec.org/advisories/RUSTSEC-2026-0374.html))
  remains an unmaintained build-time i18n dependency in `age` 0.13. Its sole
  direct dependent is
  [`i18n-config` 0.4.8](https://docs.rs/crate/i18n-config/0.4.8/source/Cargo.toml);
  CI checks that exact set. This is a maintenance warning with no patched
  version. Replacement in the i18n dependency chain remains a follow-up.

Review upstream fixes and actual call paths before changing a version or
extending an exception. Dependency checks supplement code review and regression
tests. A passing check covers findings in the database used for that run.
