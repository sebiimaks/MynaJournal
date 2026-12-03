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
An exception with `allowed_dependents` requires the exact reviewed set of direct
dependent packages and versions. Missing graph evidence, additional callers and
changed caller versions fail the check.

The 28 October 2026 review removed the affected Tokio and LRU versions and the
unmaintained `paste` dependency. After the 3 December 2026 review, five findings
remain in the lockfile:

- `curve25519-dalek` 4.1.3
  ([`RUSTSEC-2026-0620`](https://rustsec.org/advisories/RUSTSEC-2026-0620.html))
  is used only through `x25519-dalek` 2.0.1 in the normal/build graph. The advisory
  explicitly excludes X25519 x-only multiplication. Peer-key operations use
  Montgomery multiplication; public-key derivation uses a fixed basepoint,
  rather than an attacker-chosen Edwards or Ristretto point. The app uses
  explicit scrypt and X25519 `age` identities. The security check verifies the
  exact direct-dependent set, so adding another caller or changing its version
  requires review. Stable release toolchains additionally avoid this version's
  nightly-only AVX-512 backend. This decision does not mark the crate generally
  unaffected or accept other advisories.
- `crypto-bigint` 0.5.5
  ([`RUSTSEC-2026-0387`](https://rustsec.org/advisories/RUSTSEC-2026-0387.html))
  is used by P256/HPKE recipient code in the locked `age` 0.12.1 dependency.
  The 3 December 2026 review reconfirmed the journal-protection paths: individual
  notes and wrapped journal keys require scrypt envelopes, while journal records
  use explicit X25519 recipients and identities. The reviewed X25519 implementation
  uses `x25519-dalek`, HKDF
  and ChaCha20-Poly1305, and ignores other recipient stanzas before key operations.
  The app does not invoke generic identity dispatch or P256/HPKE recipients.
  Regression tests cover these envelope restrictions. The patched version is
  0.7.6 or later, outside the compatible range of its sole direct dependent,
  `elliptic-curve` 0.13.8. CI now checks that exact direct-dependent set.
  Reassess this exception if `age`, identity dispatch or recipient types change;
  this is not a general claim that the dependency is unaffected.
- `rsa` 0.9.10
  ([`RUSTSEC-2023-0071`](https://rustsec.org/advisories/RUSTSEC-2023-0071.html))
  belongs to optional dependency features that are absent from the application's
  normal/build graph. CI fails if it becomes enabled. The 3 December review
  reconfirmed this; SSH recipients and MySQL are
  not enabled. Adopting the patched RSA 0.10 series requires downstream updates.
- `basic-toml` 0.1.10
  ([`RUSTSEC-2026-0374`](https://rustsec.org/advisories/RUSTSEC-2026-0374.html))
  is an unmaintained build-time i18n dependency of the current `age` release.
  The 3 December review confirmed its sole direct dependent is
  [`i18n-config` 0.4.8](https://docs.rs/crate/i18n-config/0.4.8/source/Cargo.toml);
  CI now checks that exact set. The current i18n dependency still uses
  `basic-toml`, including with `age` 0.13, so that upgrade alone will not remove
  the warning. The advisory reports maintenance status and has no patched version.
- `chrono` 0.4.45
  ([`RUSTSEC-2026-0543`](https://rustsec.org/advisories/RUSTSEC-2026-0543.html))
  is unmaintained. This advisory reports no vulnerability and has no patched
  version. The 3 December 2026 review reconfirmed its direct use and SQLx date
  integration and retains this exact version while preparing the migration
  below. It does not accept a vulnerability advisory for Chrono or another
  package version.

The 3 December review did not extend any deadline. All five decisions expire
on **31 December 2026**; the check fails starting on that date. Review upstream
fixes and the actual call paths before changing a version or extending an
exception.
Dependency checks supplement code review and regression tests; a passing check
means there are no unreviewed findings in that database, not that the app is
guaranteed free of vulnerabilities.

## age migration follow-up

[age 0.13](https://github.com/str4d/rage/releases/tag/v0.13.0) changes several
crypto dependencies and gates existing X25519 encryption APIs behind its
`legacy` feature. Since this app disables default features, this requires an
explicit compatibility migration. Resolve `curve25519-dalek` to **5.1.0 or later**
(5.0.0 is still affected), verify decryption of existing protected notes,
wrapped journal keys and journal records, and refresh dependency notices and
advisory decisions before adopting it. The reviewed exception preserves the
current encryption implementation while that migration is prepared.
The migration must also remove affected `crypto-bigint` versions or resolve them
to **0.7.6 or later** throughout the graph. Track replacement of `basic-toml` in
the i18n dependencies separately;
the `age` version change alone does not remove that maintenance warning.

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
