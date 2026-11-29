# Dependency security checks

The `Dependency security` workflow checks the locked dependency graph against the
current RustSec database on pull requests, main pushes, manual runs and weekly.
It runs only in development/CI; the journal app does not contact an advisory
service or add network activity.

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

With `cargo-audit` 0.22.2 installed, run:

```sh
cargo fetch --locked
python3 scripts/test-audit-dependencies.py
python3 scripts/audit-dependencies.py
```

An existing database checkout can be supplied with
`--database /path/to/advisory-db --no-fetch`. Refresh that checkout before treating
the result as a current security review.

## Reviewed exceptions

`advisory-exceptions.json` records exact advisory IDs, package versions, warning
categories, reasons and expiry dates. New findings, changed versions, expired
decisions and obsolete exceptions fail the check. The script also checks the
normal/build graph with every application feature and target enabled.

The 28 October 2026 review removed the affected Tokio and LRU versions and the
unmaintained `paste` dependency. After the 29 November 2026 review, four findings
remain in the lockfile:

- `crypto-bigint` 0.5.5 (`RUSTSEC-2026-0387`) is used by P256/HPKE recipient code
  in the locked `age` 0.12.1 dependency. The 9 November 2026 review checked the
  added journal-protection paths: individual notes and wrapped journal keys
  require scrypt envelopes, while journal records use explicit X25519 recipients
  and identities. The reviewed X25519 implementation uses `x25519-dalek`, HKDF
  and ChaCha20-Poly1305, and ignores other recipient stanzas before key operations.
  The app does not invoke generic identity dispatch or P256/HPKE recipients.
  Regression tests cover these envelope restrictions. Reassess this exception if
  `age`, identity dispatch or recipient types change; this is not a general claim
  that the dependency is unaffected.
- `rsa` 0.9.10 (`RUSTSEC-2023-0071`) belongs to optional dependency features that
  are absent from the application's normal/build graph. CI fails if it becomes
  enabled. SSH recipients and MySQL are not enabled.
- `basic-toml` 0.1.10 (`RUSTSEC-2026-0374`) is an unmaintained build-time i18n
  dependency of the current `age` release. The advisory reports maintenance
  status rather than a vulnerability.
- `chrono` 0.4.45
  ([`RUSTSEC-2026-0543`](https://rustsec.org/advisories/RUSTSEC-2026-0543.html))
  is unmaintained. This advisory reports no vulnerability and has no patched
  version. The 29 November 2026 decision temporarily retains this exact version
  while preparing the migration below. It does not accept a vulnerability
  advisory for Chrono or another package version.

All four decisions expire on **31 December 2026**. Review upstream fixes and
the actual call paths before changing a version or extending an exception.
Dependency checks supplement code review and regression tests; a passing check
means there are no unreviewed findings in that database, not that the app is
guaranteed free of vulnerabilities.

## Chrono migration follow-up

Before the review deadline, evaluate a maintained date library and prepare a
separately tested migration. Chrono's maintainer
[recommends Jiff](https://github.com/chronotope/chrono/issues/1768); RustSec also
lists `time` as an alternative. This release does not attempt that migration.
Removing Chrono requires more than changing a dependency version:

- Preserve saved date representations and round trips in JSON, SQLite, File and
  VJOURNAL, including encrypted entries and whole journals.
- Replace SQLx's Chrono integration without changing existing database values.
- Test local timezone conversion, daylight-saving gaps and overlaps, calendar
  editing, date limits, and both displayed time formats.
- Preserve `auto_title` date-format behavior and existing custom formats.
- Remove the exact maintenance exception once Chrono leaves the lockfile, and
  review the replacement's dependency licences and current advisories.
