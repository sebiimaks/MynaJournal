# Licensing and attribution review — 28 October 2026

This review covers the current MynaJournal working tree, its inherited source
and assets, the 501 external packages in `Cargo.lock`, and the Mac/Debian/static
Linux distribution paths. The initial review covered the MynaJournal rename,
artwork, menu and Priority changes released in 0.19.0. This update covers the
subsequent dependency changes in the local security and reliability work. It is
a technical compliance review, not a
legal opinion or a guarantee about third parties' underlying rights.

## Upstream permission and attribution

The root [LICENSE](../LICENSE) is unchanged from
[TUI-Journal's MIT license](https://github.com/AmmarAbouZor/tui-journal/blob/main/LICENSE),
including `Copyright (c) 2023 Ammar Abou Zor`. The reviewed kotachisam fork has
the same license. MIT permits modification, renaming and redistribution while
requiring the copyright and permission notices to accompany copies or
substantial portions. It does not require changes to be contributed upstream.
The upstream contribution/AI policy governs contributions; it is not an
additional condition in the MIT license.

[ATTRIBUTION.md](../ATTRIBUTION.md) records the original project, inherited
contributors, adapted library code and assets. README dependency credits now
name the actual editor library, ratatui-textarea. Its full MIT notice retains
rhysd's copyright; the original tui-textarea 0.7.0 notice is also explicitly
retained for the application's adapted clipboard mappings. Citation metadata
distinguishes
the fork maintainer from its upstream origin, and CODEOWNERS names the fork's
maintainer without implying upstream responsibility.

## Gaps corrected

- Previously distributed binaries lacked a complete dependency-notice bundle.
  [THIRD_PARTY_NOTICES.txt](../THIRD_PARTY_NOTICES.txt) now retains full notices,
  including nested native/data components that package SPDX fields omit. The
  exact crate archives and collected texts were checked against their hashes.
- `option-ext` 0.2.0 uses MPL-2.0. Its complete unchanged published source is
  included in the bundle and exposed by `mjournal licenses`; recipients do not
  need a separate download to obtain it. The MPL component remains MPL-licensed.
- libgit2's native GPLv2 license includes an explicit linking exception. Its
  full license and bundled notices are preserved; the unchanged library can be
  linked with this application without relicensing the app under the GPL.
- An inherited configuration helper copied Serde documentation, whose
  repository uses CC BY-SA 4.0 rather than the Serde crate's MIT/Apache licenses.
  The copied visitor/comments were removed and replaced with a small derived
  string-or-table decoder. Existing string/table formats and validation are
  covered by regression tests. Historical provenance is recorded in ATTRIBUTION.
- A test-only model referencing Linux kernel color-handling internals was
  replaced with independent terminal-output assertions. This avoids retaining
  that implementation model; it is not a conclusion that protocol facts or
  every former test expression were copyrightable. Production drawing is
  unchanged and all 256 indexed colors are checked.

The executable embeds the project license, attribution and third-party notices
and prints them before accessing settings or journals. Debian packages also
install the documents and check them in CI. The offline notice check rejects
dependency changes or corrupted/incomplete recorded notices/source.

## AI artwork

The maintainer clarified that the supplied Myna artwork was generated using
ChatGPT/OpenAI, and permitted MIT distribution to the extent they hold rights.
It is described as AI-generated, without claiming human authorship or exclusive
copyright. [OpenAI's terms](https://openai.com/policies/row-terms-of-use/) assign
OpenAI's rights, if any, in output to the user, subject to applicable law; they
also leave responsibility for input rights and use of output with the user.
That assignment is not proof of originality or third-party clearance.

## Scope and follow-through

The reviewed current tree has no identified outstanding upstream-MIT notice
gap. Dependency and runtime licenses retain their separate terms. The objc2
project's own Apple SDK licensing qualification is retained in the notice
bundle; this review does not resolve that upstream legal ambiguity.

The initial corrections are included in MynaJournal 0.19.0. The dependency
snapshot update described below is included in MynaJournal 0.20.0.
These reviews do **not** retroactively
change older tags, published source archives, workflow artifacts or existing
installations; old releases should not be described as having passed this review.
Following the maintainer's subsequent release request, 0.19.0 includes Mac and
Debian binaries with these notices, as well as source archives and workflow
artifacts.

Runtime coverage is version-specific: Rust 1.99.1 and Zig 0.15.2 where used.
See [the maintenance procedure](README.md) before redistributing builds made
with different toolchains, modified dependencies or additional native code.

## Dependency snapshot update — 30 October 2026

Updated `libz-sys` from 1.1.29 to 1.1.31 for RUSTSEC-2026-0418. The published
crate archive matches its locked SHA-256. Its MIT, Apache-2.0 and bundled zlib
licence files are byte-for-byte identical to the previously reviewed versions;
the bundled native sources are also unchanged. Only package metadata, the
crate's own lockfile and its build script changed. The snapshot retains the
existing licence selection and notice texts, with updated version, checksum
and source-commit provenance. The inventory still contains 501 external packages.

## Dependency snapshot update — 28 October 2026

The locked inventory now contains 501 external packages: 91 package versions
were added or updated and 12 former versions were removed. Every changed cached
crate archive was checked against its SHA-256 in `Cargo.lock`. Notices and
source-header excerpts were collected from those verified archives, including
nested files. All 410 unchanged package records, the complete `option-ext`
source appendix, and the native-runtime files remain unchanged.

The update retains the following notices that package metadata or root licence
files alone do not fully capture:

- `lab`'s SIMD math includes the Zlib notices of Giovanni Garberoglio and
  Julien Pommier. `minimal-lexical` retains Go's BSD-3-Clause notice for its
  optional Bellerophon implementation, Sun's notices for its optional math
  routines, and the provenance of its fast-float-derived implementation.
- `termina` retains its README's Crossterm and TermWiz MIT grants and the
  Alice Maz/rust-base64 notice embedded in its base64 implementation. Additional
  source copyright notices are retained for `atomic`, `document-features`,
  `euclid`, `memmem`, `memoffset`, `pest` and related crates, among others.
- `termwiz` contains Unicode 16 tables, widecharwidth-derived code under CC0,
  and a transformed Nerd Fonts codepoint-name mapping under its source-code
  MIT grant. The original source headers, Unicode licence, widecharwidth
  dedication, CC0 legal text, and complete Nerd Fonts licensing file are kept.
  This mapping does not bundle font files. The font terms in the complete
  upstream licence remain verbatim; `deltae`'s published documentation does
  contain fonts, whose separate OFL notices are also retained conservatively.
- `compact_str` retains provenance for its Rust-derived code and Unicode
  tables; the native-runtime section already supplies Rust's full notices.
  `ucd-trie`'s generated Unicode test-data notice is included, even though that
  module is compiled only for that dependency's own tests. The `ratatui-widgets`
  no-std math polyfills retain their micromath attribution and MIT grant.
- `finl_unicode` declares `Unicode-DFS-2016` in its package metadata, but its
  published `LICENSE-UNICODE` is explicitly Unicode License V3. The declared
  metadata is preserved; the selected additional licence records `Unicode-3.0`.
  Both its licence's 1991–2023 copyright and its README's 1991–2025 copyright
  are retained without rewriting either. `wezterm-bidi`'s combined MIT and
  Unicode-DFS-2016 notice remains under those stated terms.

`ratatui-termina`, `vtparse` and `wezterm-input-types` omit their full licence
files from the published crates. Their upstream files were retrieved at the
exact commits recorded in each crate's `.cargo_vcs_info.json`, with immutable
source URLs and text hashes in the snapshot. The complete WezTerm root notice
mentions fonts shipped by WezTerm itself; those references do not mean that
these smaller crates or MynaJournal include the WezTerm font distribution.

Some input provenance cannot be reconstructed exactly from the published
sources. Termwiz's generator downloads Nerd Fonts' `master/glyphnames.json`
without recording its revision. Its widecharwidth header records generator
object hashes and Unicode input hashes, but not a licence revision. The
fast-float-rust and micromath adaptation references likewise omit the original
revision. Their licence files were retained from immutable upstream commits
resolved during this review, with the original adaptation references kept.
These are licence snapshots, not assertions that the exact original input
revision has been identified. No source code was changed or newly relicensed
as part of the notice update.

### Validation of this update

- All 91 changed crate archives match their locked checksums.
- The offline generator accepts all 501 package records, every notice hash,
  the complete MPL source appendix, and unchanged native-runtime hashes.
- All seven notice-integrity tests pass.
- The CLI regression verifies that the executable prints the complete embedded
  notices even with invalid configuration, without creating settings, logs,
  themes or journal files.

## SQLite security update — 9 November 2026

The registry inventory now contains 500 packages, plus the explicitly recorded
vendored `sqlx-sqlite` 0.8.6 driver. `libsqlite3-sys` 0.39.1's published archive
matches its Cargo.lock checksum. Its original rusqlite MIT notice and the
SQLite 3.54.1 amalgamation's public-domain notice are retained. The enabled
bundled SQLite feature does not compile SQLCipher or enable its optional source
dependency. Rust and Zig runtime notices are unchanged.

The SQLx driver copy was compared with the checksum-verified original 0.8.6
archive. All copied Rust sources, licence files and provenance metadata are
unchanged. Its normalized dependency declaration selects the patched SQLite
runtime and explicitly retains column-metadata support; `MYNA-PATCH.md` records
those changes. The original MIT/Apache-2.0 notices remain in the distribution
bundle even though Cargo now records the driver as a local dependency.

The generator checks local dependency identities and patch paths, vendored
source-tree checksums, and original licence-file hashes. All eleven
notice-integrity tests pass, including regressions for an unreviewed local
dependency, altered or missing vendored notices, changed vendor source and a
changed patch path.

## Initial release validation — 27 October 2026

- 551 Rust tests and seven notice-integrity tests passed.
- Clippy with warnings denied, formatting, and all four individual-backend
  compile checks passed.
- Mac arm64 and static Linux amd64 release builds passed; both binaries contain
  the complete notice bundle, and the Mac command prints it byte-for-byte.
- Source-package contents include the license, attribution, notices and audit
  files. Workflow YAML parses, and the pinned Debian image exists for both
  amd64 and arm64. The Debian workflow now checks installed notice contents;
  that remote packaging job has not been run for these local changes.

## 29 November 2026 security dependency update

The 0.24.4 update replaces `libz-sys` 1.1.31 with 1.1.33, `url` 2.5.8
with 2.5.9, `rustix` 1.1.4 with 1.1.6, and the URL dependency
`form_urlencoded` 1.2.2 with 1.2.3. Each new published crate archive was
verified against its `Cargo.lock` SHA-256 before its manifest, licence files,
source attributions and bundled native-code notices were reviewed. No new
licence terms were introduced by these updates.

The root MIT/Apache notices of all four crates, rustix's copyright and LLVM
exception notices, and the bundled zlib licence are byte-for-byte identical to
their previously recorded texts. Records now point to the new exact crate
versions and published VCS revisions. Rustix 1.1.6 adds `src/types.rs` copied
from libc: its source-header attribution is retained together with libc's MIT
notice fetched from the exact referenced revision
`008f905256d27eb5dd416d0976678ee6c2855554`. That MIT text was already present
in the snapshot; its immutable provenance is now also attached to rustix.

The selected `libz-sys` licence is recorded as **MIT AND Zlib** to distinguish
the Rust wrapper from the conventional bundled zlib implementation. Inspection
of `src/zlib/zlib.h` confirms zlib **1.4**, dated 4 November 2026; some build
comments still mention earlier zlib versions. The feature graph does not
enable zlib-ng, and the native build source list does not compile the bundled
contrib examples (dotzlib/minizip). The macOS release's `LIBZ_SYS_STATIC=1`
uses the conventional bundled source; builds that find a system zlib use that
platform library instead. The existing complete zlib notice retains its
1995–2026 copyright, and the Rust/toolchain runtime snapshot remains unchanged.

## Day One export dependencies — 29 November 2026

The ZIP export adds four exact registry packages: `zip` 9.9.0,
`constant_time_eq` 0.6.2, `crc32fast` 1.5.0, and `typed-path` 0.13.0.
All four published archives were verified against their Cargo.lock SHA-256
before reviewing their manifests, source headers, licence files and README
attributions. Existing dependency versions and runtime notices are unchanged.

The selected licences are MIT for `zip`, `crc32fast` and `typed-path`, and
MIT-0 for `constant_time_eq`; all published alternative licence texts are
retained as well. The constant-time comparison README's inspiration statement
and the CRC implementation's algorithm source-header citation are preserved.
`typed-path` publishes an MIT grant without a copyright-holder line; its text
is retained unchanged, and the archive's author metadata is recorded separately.

The `zip` dependency disables default features and writes stored ZIP entries.
It introduces no compression, ZIP encryption, or native-code dependency.
Its README mentions separately licensed test data, but those test fixtures are
absent from the published archive and are not included in MynaJournal. No Day One
sample contents or third-party converter code are bundled with the application.

The generated distribution notice snapshot and all eleven notice-integrity
tests pass with these four additions.

## Crypto and date-library migration — 3 December 2026

All 55 added or changed registry archives were verified against Cargo.lock
SHA-256 checksums before reviewing manifests, licence files, source headers and
copied-code attributions. Unchanged package records retain their original review;
removed versions leave the generated inventory. The Rust and native runtime
versions and notices are unchanged.

The age 0.13 and age-core 0.13 archives omit the workspace licence files, so the
MIT and Apache texts were retrieved from their published source revision
`be76859e15521b697a69a22db6dd6253027a9fc0`. The RustCrypto packages use their
published MIT option, retaining the alternative Apache texts as well. The
inventory also preserves source attributions for copied inversion, Montgomery
arithmetic, Fiat-generated fields, humantime, cfg-if, and Poly1305 routines.

curve25519-dalek 5.1.0 includes Go ed25519's BSD notice and the Lizard MIT grant
in `ACKNOWLEDGEMENTS.md`; its selected licence is recorded as **BSD-3-Clause AND
MIT**. x25519-dalek retains its BSD-3-Clause notice. Fiat Cryptography's AUTHORS,
COPYRIGHT and all three licence choices are retained.

bech32's error module and the source of keccak's ARM permutation implementation
carry CC0 grants in addition to their packages' MIT option. Both records therefore
select **MIT AND CC0-1.0**, preserve the source attribution and include the full
CC0 legal text. The keccak attribution is from the exact XKCP/K12 source revision
referenced by its ARM backend, including the implementer's waiver and the
underlying routine's permission statement.

Jiff's crates use the MIT option and retain COPYING and Unlicense texts.
Jiff's Windows-to-IANA mapping additionally uses Unicode CLDR data, so its
selected licence is **MIT AND Unicode-3.0**. All 142 mapping pairs match CLDR 49
at `96e54b273d2da4ec6fbad350ba19ff23fa24a588`; the complete licence, XML copyright
header, and Jiff generator's provenance comment are retained at immutable URLs.
The generator accepts an XML input without recording its revision, so this is
a verified matching source snapshot, not a claim about the exact original input
revision. The separately restricted LDML specification described in the complete
CLDR licence is not included in the mapping data.
`jiff-tzdb` 1.0.0 identifies its embedded data as IANA **2026f**; its data-only
distribution licence is preserved. The separately licensed date.c and strftime
code mentioned in that licence is not part of the generated TZif data.
portable-atomic-util's Arc and Wake ports retain their source-revision headers,
the introductory Rust copyright statements, and the corresponding Rust 1.93 and
1.84 MIT texts. These are copied-code notices, not a change to the toolchain used
to build MynaJournal.

## Security patch refresh — 10 December 2026

The published `p521` 0.14.1 and `serde_json` 1.0.157 archives were verified
against their Cargo.lock SHA-256 checksums before reviewing their manifests,
source changes and attribution statements. These are the only package changes
in this refresh; the Rust and native runtime inventory is unchanged. The exact
published source revisions are recorded in `registry.json`.

Both packages retain their MIT option and byte-identical MIT and Apache licence
texts. P-521's Fiat Cryptography attribution excerpt in `src/arithmetic/field.rs`
also remains byte-identical and was verified against the new archive. The source
diffs introduce no additional third-party licence statements. The review also
captures serde_json's existing `src/lexical/mod.rs` header, which credits Alexander
Huszagh for its adapted lexical code under MIT or Apache-2.0. This header was
missing from the earlier snapshot; the MIT selection covers it, and the exact
published excerpt is now retained alongside the existing licence texts.

P-521's declared minimum Rust version rises from 1.85 to 1.87; serde_json retains
1.71. Both remain below MynaJournal's declared minimum of 1.92. The new serde_json
manifest no longer declares authors, so its inventory record omits that metadata
while preserving the upstream notices unchanged.

## Withdrawn crate versions — 15 December 2026

The review verified the published archives for `serde`, `serde_core` and
`serde_derive` 1.0.230, `pin-project-lite` 0.2.19 and `clipboard-win` 5.4.3
against the Cargo.lock SHA-256 checksums. Manifest and source changes introduce
no additional third-party attributions. The Serde crates and pin-project-lite
retain their MIT option and byte-identical MIT and Apache licence texts.

The clipboard-win archive omits its BSL-1.0 text. The
[licence at the published revision](https://raw.githubusercontent.com/DoumanAsh/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/LICENSE)
matches the existing notice byte for byte. The vendored SQLx tree checksum
changed only because `MYNA-PATCH.md` updates the compiler compatibility
explanation. The driver, licence files and runtime inventory are unchanged.
