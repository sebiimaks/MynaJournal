# Changelog

All notable changes to this project are documented in this file.

## Unreleased

## 0.26.2 - 2026-12-15

**Recommended for SQLite and JSON users.** This release fixes a redo bug that
could overwrite or delete a new entry after another entry was deleted.

- Keep redo actions for unrelated entries and discard obsolete actions after a successful edit or deletion.
- Prevent layout saves and log rotation from overwriting journals, including when a launch uses a different storage path. Protect pending import files too.
- Preserve unchanged calendar properties, including start times, time zones and multilingual descriptions, when editing VJOURNAL entries.
- Keep JSON journals with unknown entry fields readable and refuse saves that would drop those fields.
- Check protected journals for missing or inconsistent components during backup and restore. Verify recovery files before resuming interrupted cleanup.
- Show the version beneath the journal selector and clarify that the deletion prompt refers to the selected entry.
- Make `q` leave multi-select even when details are hidden.
- Replace five withdrawn crate versions, add weekly checks and renew the two scoped dependency exceptions to 31 March 2027.

### Upgrading

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package for
your architecture, for example `sudo apt install ./myna-journal_0.26.2-1_amd64.deb`.

Existing journals need no conversion. If an encryption change is interrupted,
reopen with 0.26.2 or newer to resume cleanup. If recovery cannot verify a file,
keep all remaining files together for manual inspection. See the
[recovery guide](https://github.com/sebiimaks/MynaJournal/blob/v0.26.2/JOURNAL-LOCKING.md#upgrading-older-encrypted-journals).

## 0.26.1 - 2026-12-12

- Use age's ML-KEM-768 + X25519 post-quantum hybrid for newly protected journals
- Add Security → Upgrade journal encryption for existing X25519 journals, with current-password verification, a fresh key, verified encrypted staging and interruption recovery; upgraded journals require this release or newer
- Stop journal conversion on failed storage flushes and resume interrupted cleanup using durable ownership records; test directory-sync failures in macOS and Linux CI
- Make the first main-screen Enter dismiss the opening artwork and show details without entering edit mode or changing selection; subsequent Enter presses keep their usual behavior

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.26.1-1_amd64.deb`.
Installing this release preserves existing journals, passwords and settings;
existing encrypted journals remain readable without conversion.

The first main-screen **Enter** now previews the selected entry and shows details
without changing mode or focus. A later **Enter** performs its usual action.

Newly protected journals use post-quantum hybrid encryption. To upgrade an existing
encrypted journal, first make a native backup including its `.myna-lock.json`
header, then choose **! → Security → Upgrade journal encryption** and enter the
current password. This is an explicit conversion, not part of installing the app.
Upgraded journals require MynaJournal **0.26.1 or newer**; old backups retain their
original encryption. See the [journal upgrade guide](https://github.com/sebiimaks/MynaJournal/blob/v0.26.1/JOURNAL-LOCKING.md#upgrading-older-encrypted-journals).

## 0.26.0 - 2026-12-11

- Open password-protected journals with Hide details enabled after unlocking, preserving the opening artwork and Ctrl-O reveal control
- Add optional date-format presets in Config → General for entry lists, entry dialogs and new date-based titles, adapted from upstream TUI-Journal
- Preserve the existing default appearance, local time editing, saved timestamps and the original date format of recovered drafts
- Show the ASCII artwork in the entry pane whenever a journal opens, keeping it visible while browsing until the first Enter press on the main screen; then resume normal entry previews
- Update p521 and serde_json to patched releases for newly reported RustSec advisories, and refresh their distribution notices

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.26.0-1_amd64.deb`.
Existing journals, passwords and settings are preserved; no conversion is needed
from 0.25.0.

Protected journals now start with details hidden after unlocking. Press **Ctrl-O**
to reveal the text. The entry pane shows the opening artwork until the first
main-screen **Enter** press, which preserves Hide details. Choose an optional date
preset in **Config → General → Date format**; the default retains the existing
date display and saved timestamps are unchanged.

## 0.25.0 - 2026-12-03

- Add local Day One JSON and ZIP exports for one entry or a selection, preserving titles, dates, text, tags, and readable mood, priority and prompt metadata
- Place exported prompts above the entry body and add `prompt` and `mood:low` / `mood:average` / `mood:high` tags
- Add format selection to the export dialog, with explicit plaintext consent for protected entries and atomic, private destination writes
- Update the Global Keybindings and Multi-Select Mode help wording
- Reset undo/redo history and multi-selection after a successful reload to protect externally changed entries and native metadata
- Reject deletion of entries that are no longer loaded and keep bulk-delete selection accurate after partial failures
- Migrate to age 0.13 with patched curve25519-dalek and crypto-bigint, retaining compatibility with existing encrypted notes and journals
- Replace Chrono with maintained time and Jiff libraries while preserving saved dates, authenticated date text, SQLite representations, timezone editing, and existing date limits
- Remove the three resolved dependency-security exceptions and refresh distribution notices; retain the two remaining scoped exceptions, expiring on 31 December 2026
- Fix export-dialog test expectations for macOS temporary-path aliases and run macOS tests in regular CI
- Assign dependency updates to the MynaJournal maintainer and enforce the reviewed versions and dependency paths in CI

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.25.0-1_amd64.deb`.
Existing journals, passwords and settings are preserved; no conversion is needed
from 0.24.4. The existing date display and all current app features remain intact.

To export to Day One or BlueCircle, press **>** on an entry or a selection, then
press **Tab** in the export dialog to select **Day One ZIP** or **Day One JSON**.
These exports are unencrypted; protected entries must be unlocked and their
plaintext export confirmed. Use native backups to retain MynaJournal's complete
data and protection settings. See [exports](https://github.com/sebiimaks/MynaJournal/blob/v0.25.0/README.md#choosing-storage)
and the [dependency review](https://github.com/sebiimaks/MynaJournal/blob/v0.25.0/security/README.md)
for format details and the remaining security exceptions.

## 0.24.4 - 2026-11-29

- Make Ctrl-O Hide details available in every journal, including unencrypted journals, while preserving individual entry password controls
- Keep editable masking across editor modes and dialogs, with dates, times and generated lock indicators remaining readable
- Preserve encrypted unsaved drafts when quitting with details hidden, and keep Ctrl-L available to lock notes from hidden dialogs
- Require revealing details before launching an external editor
- Update libz-sys, URL and rustix dependencies to address new RustSec security advisories, and refresh their distribution notices

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.24.4-1_amd64.deb`.
Existing journals and settings are preserved; no migration is needed from 0.24.3.

Press **Ctrl-O** to hide or reveal entry titles, tags and content in any journal.
You can continue typing with the current word visible. This changes the display
only; it does not enable encryption or replace password protection.

Chrono's new maintenance warning has an exact-version review through
31 December 2026 while a separately tested date-library migration is planned.
It is not a reported vulnerability. See the
[dependency review](https://github.com/sebiimaks/MynaJournal/blob/v0.24.4/security/README.md)
for the patched advisories and migration requirements.

## 0.24.3 - 2026-11-10

- Add Config → Storage → Move journal with verified native copies, encryption-header relocation, conflict checks, and recoverable originals across all four backends
- Clarify that direct storage-path edits select a location without migrating entries or journal protection
- Show journal conversion failures in a persistent, scrollable error dialog instead of returning to password setup; identify files blocking conversion while preserving unrelated data
- Rename the Literal title mode to Custom text and clarify that a blank default still requires a title when creating an entry
- Remember custom title text across mode changes, saves and restarts while preserving existing `auto_title` configurations

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.24.3-1_amd64.deb`.
Existing journals and settings are preserved; no migration is needed from 0.24.2.

Use **Config → Storage → Move journal** to relocate a journal, including its
encryption header. Choose a new destination folder, review the resulting storage
path, and confirm. Reopen the journal after moving; protected journals use the
same password. The original data is retained in a recovery folder whose path is
shown after the move. Editing a storage path directly still does not move data.

## 0.24.2 - 2026-11-10

- Keep entry layout, dates and times visible when Hide details is enabled; replace word characters in titles, tags and content with random characters
- Allow editing while details are hidden, showing only the word being typed until a space, punctuation, navigation or focus change conceals it; keep apostrophes and hyphens within the current word
- Keep the typed word onscreen after combined Unicode characters in unwrapped mode, and preserve selection highlighting when tabs or wide characters are clipped at pane edges

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.24.2-1_amd64.deb`.
Existing journals and settings are preserved; no migration is needed from 0.24.1.

Hide details remains a display-only control. Dates, times, punctuation and the
word being typed remain visible; close a protected journal when you need a
password to reopen it.

## 0.24.1 - 2026-11-09

- Centre the journal selector beneath the ASCII MynaJournal wordmark, replacing the large circular logo on the selection screen
- Keep the heading and dialog centred together as the terminal resizes; use plain title text or omit the heading when space is limited so journal controls stay accessible
- Preserve the selector's control-based width, equal padding, highlighted commands and right-aligned Locked labels

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.24.1-1_amd64.deb`.
Existing journals and settings are preserved; no migration is needed from 0.24.0.

## 0.24.0 - 2026-11-09

- Add opt-in whole-journal password protection under Config → Security, with password changes, protection removal and a right-aligned Locked indicator in the journal selector
- Encrypt entry titles, dates, content, tags, priority, moods, prompts and supported native metadata across all four backends; close the unlocked session when leaving a journal
- Replace Entry security with Hide details in protected journals: Ctrl-O conceals the screen across editing modes and dialogs, pauses interaction, and restores the same view and drafts when pressed again
- Consolidate individually protected entries under the journal password only after confirmation and successful entry-password checks
- Include the journal key header in native backups and restores; guard conversion staging, interrupted recovery, concurrent writes and paths used for backups, exports and logs
- Preserve auto-title, word wrap and journal prompts while disabling external editors and automatic clipboard synchronization in protected journals; confirm explicit plaintext copying and exports
- Update SQLite to 3.54.1 to address RUSTSEC-2026-0459, using a narrowly scoped SQLx driver dependency patch that retains Rust 1.92 compatibility

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.24.0-1_amd64.deb`.
Existing journals and settings are preserved; journal protection is off until you
enable it for a journal. Older app versions cannot open protected journals.

Keep the essential `.myna-lock.json` key header with its journal data; native
backups include it automatically. Changing a password does not revoke older key
headers and backups. **Ctrl-O hides the screen; closing the journal requires a
password to reopen it.** See the
[journal-locking guide](https://github.com/sebiimaks/MynaJournal/blob/v0.24.0/JOURNAL-LOCKING.md)
for storage, recovery and privacy details.

## 0.23.1 - 2026-11-09

- Add a startup journal selector beside the MynaJournal artwork, with Personal as the existing default journal and controls to create and delete separate journals
- Give additional journals independent backend files, settings, exports and app state while sharing the collection's themes
- Move deleted journals into a recoverable Deleted Journals folder after confirmation; protect Personal, journals open in another window, and externally configured storage
- Keep storage defaults inside each managed journal and protect journal collections from accidental export overwrites
- Return to Select Journal when closing a journal, preserving save/discard/cancel checks and locking protected notes before reopening; quit the app from the selector
- Redraw fullscreen views without cursor queries when opening a journal, locking notes or returning from an external editor
- Release journal locks immediately when closing a session or completing a catalog update, even if a subprocess temporarily retains a file handle
- Move Help to the end of the main screen controls
- Build Mac release archives on the supported macOS 15 runner after GitHub retired macOS 14

This is the first published release with separate journals. The 0.23.0 tag was
created, but its release was not published because the Mac runner was retired.

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.23.1-1_amd64.deb`.
Existing journals and settings appear under **Personal** without being moved.
Press **q** inside a journal to return to **Select Journal**, then **q** again
to exit the app. Added journals use separate storage and settings; deleting one
moves it to **Deleted Journals** for recovery. See
[journal storage and recovery](https://github.com/sebiimaks/MynaJournal/blob/v0.23.1/CONFIGURATION.md#separate-journals).

## 0.22.1 - 2026-11-02

- Add a per-entry Yes/No prompt choice, defaulting to Yes, beside the mood question in new-entry dialogs; stack the questions on narrow terminals
- Preserve the choice through save retries and encrypted draft recovery, while respecting the mood and prompt settings

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.22.1-1_amd64.deb`.
Existing journals and settings are preserved; no migration is needed from 0.22.0.
Choosing No skips the new entry's prompt while retaining its mood. Existing
entries keep their saved prompts.

## 0.22.0 - 2026-11-01

- Add optional Low, Average and High moods to entry dialogs, with `[-]`, `[~]` and `[+]` markers in the entries pane
- Choose a matching prompt locally from 120 bundled prompts when creating an entry with a mood; retain the original prompt through mood edits, undo/redo and reopening
- Show the prompt in a centred box at the top inside the content pane, with Ctrl-G to hide or show it while browsing or editing
- Add live mood and prompt preferences under Config → Entries; hiding moods also disables prompt creation and display without deleting saved values
- Preserve moods and prompts across all four backends, structured transfers and native backups; encrypt both with protected notes and hide them while locked
- Hide Priority by default while preserving explicit preferences and existing values; refine the mood layout and make the new-entry popup another 10% narrower

JSON stores with mood/prompt data use version 3, plain-text/Markdown entries with
these fields use front-matter version 3, and structured transfers use version 102.
Earlier formats remain readable. SQLite adds the new columns automatically.
Use a mood-aware MynaJournal build with these stores and transfers.

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.22.0-1_amd64.deb`.
Existing journals and settings are preserved. Mood and prompts can be disabled
under **Config → Entries** without deleting their saved values.

## 0.21.0 - 2026-11-01

- Show an editable **Date and Time** field in entry dialogs when time display is enabled, using the selected 24-hour or am/pm format
- Use **Create Entry** for the new-entry heading, reduce its width by 25%, and highlight entry-dialog shortcuts to match the main menu
- Handle explicit Ctrl-M confirmation and keep tag-picker shortcuts visible in narrower entry dialogs
- Show local entry times beside period-separated dates, with live settings to hide the time or use 12-hour am/pm format instead of the default 24-hour format
- Retain the time for new entries and use the same local calendar date in the entry list and metadata dialog; preserve existing timestamps when editing other metadata
- Handle calendar dates whose local midnight is skipped or repeated by clock changes without losing the entry draft
- Update `libz-sys` to 1.1.31 to prevent build-environment disclosure with newer C compiler tooling (RUSTSEC-2026-0418)

Close MynaJournal before upgrading. With Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.21.0-1_amd64.deb`.
Existing MynaJournal journals and settings are preserved; no migration is needed
from 0.20.0. Times use your computer's local timezone. Older entries may show a
time derived from midnight UTC because earlier versions saved only a date.
Use **Config → General → Show entry time** to hide times, or **Time format** to
choose 24-hour or am/pm display.

## 0.20.0 - 2026-10-28

- Keep the highlighted entry, editor and actions consistent when applying or resetting filters
- Prevent export filenames derived from titles from escaping the selected directory; confirm replacements and protect active journal/configuration files
- Create new database, export and CLI storage paths with private Unix permissions
- Respect quoted external-editor arguments, reject unsuccessful editor exits, and retain recoverable changes without automatically saving them
- Preserve native VJOURNAL metadata and recurrence families through delete/undo, and interpret SQLite filenames literally
- Validate import batches before publishing, with atomic JSON/SQLite commits and guarded file-store rollback on ordinary failures
- Report SQLite entry-ID exhaustion without panicking or committing part of an import
- Bound long title/tag previews, correct visual-mode change/cut behavior, and reuse unchanged word-wrap geometry
- Add native local backups with checksum verification and restore into a separate profile
- Apply the same manifest size limit when creating and restoring backups
- Add `Ctrl-L` to lock all open protected notes while retaining unsaved encrypted drafts
- Update terminal/editor dependencies and add CI advisory checks with exact-version, expiring exceptions; retain all four backends and refresh distribution notices

Close the app before upgrading. From Homebrew, run `brew update` followed by
`brew upgrade sebiimaks/tap/myna-journal`. On Debian, install the package matching
your architecture, for example `sudo apt install ./myna-journal_0.20.0-1_amd64.deb`.
Existing MynaJournal journals and settings are preserved; no migration is needed
from 0.19.0. See [Backups and recovery](https://github.com/sebiimaks/MynaJournal/blob/v0.20.0/BACKUPS.md)
for the new local snapshot commands. Protected notes stay encrypted in backups;
unprotected notes remain plaintext.

## 0.19.0 - 2026-10-27

### MynaJournal

- Rename the fork to **MynaJournal**, the package to `myna-journal`, and the launch command to `mjournal`
- Use `myna-journal` for the default journal, configuration, state and cache directories; preserve existing storage-format identifiers for compatibility
- Document the differences from upstream TUI-Journal, installation, daily usage and migration; testing is limited to macOS and Debian
- Publish a macOS Apple Silicon archive, Debian 12 amd64/arm64 packages, and `SHA256SUMS` alongside GitHub's source archives

### Added and improved

- Show centered MynaJournal artwork in empty note panes and at startup until the first user action
- Rename the left pane to Entries and simplify the main menu, highlighting command keys in the same style as Help
- Add **Show priority field** in Config → Entries; hiding the field preserves existing priorities and configured new-entry defaults
- Preserve unrelated files and source state when copying legacy state, and avoid overwriting an existing destination
- Retain editable word wrap, the adjustable divider, `auto_title`, named themes, local note locking and all four backends

### Licensing and distribution

- Retain the original upstream MIT license and clarify contributor, library and AI-artwork attribution
- Include reviewed third-party notices and required MPL source in packages and the executable, available with `mjournal licenses` without opening journal or configuration files
- Replace an inherited documentation-derived configuration helper while preserving string/table compatibility, and use direct terminal-output regression tests for Linux console styling
- Check notice integrity and package contents before publishing; Mac binaries bundle libgit2/zlib and use only system runtime libraries

### Upgrading from TUI-Journal / Deb Plus

The Debian package is now named `myna-journal`; installing it replaces the old
`tui-journal` package and command. Existing journals and settings are not deleted,
but the new default directory names mean they are **not automatically loaded or
migrated**. Close the app, back up your files, and follow the
[migration instructions](https://github.com/sebiimaks/MynaJournal/blob/v0.19.0/README.md#upgrading-from-tjournal)
before first launch. Explicit paths saved in your configuration keep their values.

After downloading the package matching `dpkg --print-architecture`:

```bash
sudo apt install ./myna-journal_0.19.0-1_amd64.deb
mjournal --version
```

Use the `arm64` package instead on Debian ARM64. Binaries are now attached to
releases as well as retained as workflow artifacts; earlier releases remain
source-only.

## 0.18.0+debplus.5 - 2026-10-25

### Added

- Protect individual notes with a password from the `L` note-security popup, keeping titles and dates visible while encrypting content, tags, priority, and private native metadata across all four backends
- Unlock, edit, change passwords, and remove protection locally; saved records remain encrypted while a note is open
- Lock protected notes on selection changes and after configurable inactivity, retaining unsaved content as an encrypted in-memory draft
- Preserve encrypted notes in transfer exports, require confirmation for plaintext export or system clipboard copies, and block external editors for protected notes

### Fixed

- Open a focused, masked password field directly when protecting a note, with a visible cursor and clear Enter instructions
- Use atomic, conflict-checked JSON and VJOURNAL writes and transactional SQLite updates so failed protection changes retain the previous note
- Prevent older transfer readers from silently importing encrypted notes as empty plaintext entries
- Preserve unchanged native VJOURNAL properties when removing protection, and report malformed protected records instead of hiding them
- Check all selected notes for encrypted drafts before starting bulk deletion
- Clear the visible screen and reset the cursor when exiting on a Linux TTY, preserving scrollback and avoiding leftover journal content behind the shell prompt
- Restore each terminal session only once so panic cleanup cannot erase diagnostics during unwinding

### Debian upgrade

This release contains source code only. The [Build Debian packages workflow](https://github.com/sebiimaks/tui-journal-deb-plus/actions/workflows/deb.yml) builds and installs both amd64 and arm64 packages, retaining them as workflow artifacts for 30 days. No binaries are attached to the release.

Download and extract the artifact matching your architecture from the successful run for tag `v0.18.0+debplus.5`, then close the app and run from the extracted directory:

```bash
arch="$(dpkg --print-architecture)"
sudo apt install "./tui-journal_0.18.0+debplus.5-1_${arch}.deb"
tjournal --version
```

APT upgrades earlier fork packages while preserving journals, settings, and existing theme files. If artifacts have expired, rebuild from the source tag using the [Debian instructions](https://github.com/sebiimaks/tui-journal-deb-plus/blob/v0.18.0%2Bdebplus.5/README.md#debian-and-ubuntu).

## 0.18.0+debplus.4 - 2026-10-24

### Fixed

- Clear only the visible screen before the first journal or command-progress frame, preventing old shell output from showing through on Linux TTYs while preserving scrollback
- Reset Linux-console attributes before clearing so inherited background colors and reverse video do not remain in blank areas, including after returning from an external editor

### Debian upgrade

This release contains source code only. The [Build Debian packages workflow](https://github.com/sebiimaks/tui-journal-deb-plus/actions/workflows/deb.yml) builds and installs both amd64 and arm64 packages, retaining them as workflow artifacts for 30 days. No binaries are attached to the release.

Download and extract the artifact matching your architecture from the successful run for tag `v0.18.0+debplus.4`, then close the app and run from the extracted directory:

```bash
arch="$(dpkg --print-architecture)"
sudo apt install "./tui-journal_0.18.0+debplus.4-1_${arch}.deb"
tjournal --version
```

APT upgrades earlier fork packages while preserving journals, settings, and existing theme files. If artifacts have expired, rebuild from the source tag using the [Debian instructions](https://github.com/sebiimaks/tui-journal-deb-plus/blob/v0.18.0%2Bdebplus.4/README.md#debian-and-ubuntu).

## 0.18.0+debplus.3 - 2026-10-24

### Changed

- Include only Tui (default) in new installations and generate only `theme_tui.toml` on interactive startup; preserve existing custom themes and previously generated theme files

### Fixed

- Keep Linux text-console text intensity consistent when colors or modifiers change, including default-colored text after light colors and bold or dim text with named, palette, or RGB colors
- Reset inherited bold or dim styling before drawing the first cell on the Linux console, including the next draw after a failed terminal write; leave other terminal rendering unchanged

### Debian upgrade

This release contains source code only. The [Build Debian packages workflow](https://github.com/sebiimaks/tui-journal-deb-plus/actions/workflows/deb.yml) builds and installs both amd64 and arm64 packages, retaining them as workflow artifacts for 30 days. No binaries are attached to the release.

Download and extract the artifact matching your architecture from the successful run for tag `v0.18.0+debplus.3`, then close the app and run from the extracted directory:

```bash
arch="$(dpkg --print-architecture)"
sudo apt install "./tui-journal_0.18.0+debplus.3-1_${arch}.deb"
tjournal --version
```

APT upgrades earlier fork packages while preserving journals, settings, and existing theme files. New installations generate only Tui; previously generated themes remain available as custom themes. If artifacts have expired, rebuild from the source tag using the [Debian instructions](https://github.com/sebiimaks/tui-journal-deb-plus/blob/v0.18.0%2Bdebplus.3/README.md#debian-and-ubuntu).

## 0.18.0+debplus.2 - 2026-10-24

### Added

- Add selectable named themes with activation, copying, and a full theme editor in the `!` configuration popup
- Include Tui (default) plus ten Dark and Light themes, with missing TOML files generated on interactive startup
- Add `theme write-new [NAME...]` to create a theme from the original Tui values; unnamed themes use `theme_tui_custom.toml`, then `_01`, `_02`, and so on
- Allow an empty name in the in-app theme copy prompt to use the same automatic filename sequence
- Make tag colors editable per theme and apply palette changes immediately

### Changed

- Replace `theme write-defaults` with `theme write-new`; keep `theme print-path` pointing to the themes directory and `theme print-default` printing the original Tui values
- Preserve existing theme files, customizations, and legacy selections when generating defaults; saving an inactive theme does not activate it
- Use periods in journal-list dates
- Retain configurable `auto_title`, safe editable word wrap, the adjustable divider, and all four local backends

### Fixed

- Apply the selected theme's text-selection colors when word wrap is disabled
- Protect theme creation and editing against duplicate names and external file changes with atomic saves
- Keep journaling and other configuration tabs usable when theme initialization fails

### Debian upgrade

This release contains source code only. The [Build Debian packages workflow](https://github.com/sebiimaks/tui-journal-deb-plus/actions/workflows/deb.yml) builds and installs both amd64 and arm64 packages, retaining them as workflow artifacts for 30 days. No binaries are attached to the release.

Download and extract the artifact matching your architecture from the successful run for tag `v0.18.0+debplus.2`, then run from the extracted directory:

```bash
arch="$(dpkg --print-architecture)"
sudo apt install "./tui-journal_0.18.0+debplus.2-1_${arch}.deb"
tjournal --version
```

APT upgrades the previous `0.18.0+debplus.1-1` package while preserving your journals and settings. Close the app before upgrading. If artifacts have expired, rebuild from the source tag using the [Debian instructions](https://github.com/sebiimaks/tui-journal-deb-plus/blob/v0.18.0%2Bdebplus.2/README.md#debian-and-ubuntu).

## 0.18.0+debplus.1 - 2026-10-23

### Added

- Add safe editable word wrap in the journal window and an adjustable divider between the entries list and editor
- Add the `!` configuration popup with editable settings and styling matching the help popup
- Add a local File backend with extensionless UTF-8 files by default, optional `.md` files, timestamp filenames, and portable YAML metadata
- Preserve file identities and unfamiliar metadata across edits, and support deletion undo with atomic saves and external-change conflict checks
- Publish versioned source releases and support local Debian package builds and upgrades

### Changed

- Preserve configurable `auto_title`, including blank new-entry titles by default, and retain the JSON, SQLite, and VJOURNAL backends
- Give fork releases a `+debplus.N` version suffix so Debian installations can distinguish and upgrade them
- Build and install amd64 and arm64 Debian packages in CI, retaining them as workflow artifacts for 30 days while keeping release pages source-only

### Fixed

- Retain editor state and undo/redo operations when persistence fails
- Preserve existing entry timestamps when editing other metadata
- Reject oversized file metadata before saving so every successful save can be reloaded
- Avoid a crash when saving after the last journal is deleted externally

## 0.18.0 - 2026-09-06

### Added

- Add an iCalendar VJOURNAL directory backend, included in default builds, for use with external CalDAV sync clients
- Add `auto_title` configuration to prefill new-entry titles with literal text or today's date as DD-MM-YYYY
- Support Shift+Up/Down selection in the editor's normal mode

### Changed

- Snap Up/Down and Vim-style k/j to the line start/end at the first/last editor line, including during selection
- Prefer `XDG_RUNTIME_DIR` for external-editor temporary files, falling back to the system temporary directory

### Fixed

- Keep entry attributes and undo history unchanged when saving attribute updates fails

## 0.17.0 - 2026-07-10

### Added

- Provide Linux ARM64 release binaries

### Changed

- Return focus to the entries list when pressing Escape in the editor's normal mode
- Improve JSON backend performance when assigning entry IDs and priorities
- Rename misspelled theme cursor keys while retaining compatibility with existing themes
- Use unique temporary files when opening entries in an external editor
- Add operation and path context to backend I/O errors
- Increase the minimum supported Rust version to 1.92.0
- Switch release automation to tag-based releases and remove Aeruginous changelog tooling
- Stop publishing Intel macOS release binaries

### Fixed

- Preserve an entry's original ID when undoing its deletion

## 0.16.1 - 2025-07-28

### Changed

- Remove dependency for Native TLS and OpenSSL on Linux
- Update Dependencies

## 0.16.0 - 2025-07-12

### Changed

- Use CLI arg --config for configuration directory and themes
- Remove write configuration CLI argument
- Update Dependencies

## 0.15.0 - 2025-03-28

### Added

- Filter and cycle through untagged items

### Changed

- Update rust edition to 2024 + Adjust CI Checks

## 0.14.0 - 2025-01-27

### Added

- Configuration to set the extension of the temporary file used with the external editor.
- Custom themes on user level & Styles improvements

## 0.13.1 - 2024-12-08

### Added

- A new FreeBSD port was published for tui-journal.
- Config path via CLI & State Path configurable & Fix default state path

## 0.13.0 - 2024-11-25

### Added

- Smart Case for Filter & Fuzzy Finder

### Changed

- Update dependencies & Simplified versions

### Fixed

- Fix Homebrew GitHub Action
- Increase Min Rust Version & Include minimal supported rust version in CI

## 0.12.1 - 2024-11-10

### Added

- GitHub Action to Release on Homebrew Tap

## 0.12.0 - 2024-09-27

### Added

- Provide Configuration for entries datum visibility
- Support Cycling Through Tags via Keybinding

## 0.11.0 - 2024-09-08

### Added

- Colored Tags to Journals, generated and assigned automatically

## 0.10.0 - 2024-09-01

### Added

- History Management: Provide Undo & Redo Functionalities.

### Changed

- Update Dependencies & Fix Crossterm and Raratui Breaking Changes

## 0.9.1 - 2024-07-20

### Added

- Basic Emacs keybindings to Editor Help Popup
- Show the selected index and entry count.

## 0.9.0 - 2024-05-30

### Added

- Optionally Sync Clipboard between Built-in Editor and the Operating System

## 0.8.3 - 2024-04-28

### Changed

- Added `--locked` to Install Instruction & Update dependencies

### Fixed

- Remove forgotten unused sort calls from app.
- Specify arm target on mac build and release

## 0.8.2 - 2024-02-01

### Fixed

- Change Help popup shortcut on Windows

## 0.8.1 - 2024-01-19

### Added

- Rust minimum supported version to cargo manifest

### Fixed

- Migrate changelog tooling from deprecated `-T` option

## 0.8.0 - 2024-01-16

### Added

- Add Default suggested priority while creating journals
- Add an optional priority field to the journals
- Add sort Functionality for journals
- App State (Sorting and Full-Screen Options) will be persisted
- CLI Sub-Command to assign priority to journals
- Go to Top/Bottom Journal & Page Up/Down Commands
- Sort key-map to app main footer

### Changed

- Skip Rendering the UI on Key-Release & Key-Repeat Events

## 0.7.0 - 2024-01-05

### Added

- Add full screen mode to main app view

### Changed

- Improve changelog creation logic (#279)
- Main Footer Height is calculated dynamically
- Use native rust support for async traits

### Fixed

- App will be redrawn on non-handled input
- Fix changelog creation logic
- Fix changelog tooling invocation
- Fix changelog assembly fetch depth

## 0.6.1 - 2024-01-01

### Changed

- Update Ratatui to 0.25 + Update dependencies - Ratatui has been updated in the app and in textarea to version 0.25. - Small code changes has been done due to breaking changes. - Cargo lock has been updated so we don't have references to old versions there.

### Fixed

- Ignore key events of types other than press

## 0.6.0 - 2023-12-16

### Added

- Support to Copy, Cut and Paste text between Built-in Editor and OS Clipboard

## 0.5.1 - 2023-11-28

### Added

- Navigation between journals popup inputs via arrow keys

### Fixed

- Letter V can't be typed in built-in editor insert mode

## 0.5.0 - 2023-11-26

### Added

- Horizontal Scrollbar to the Editor
- Visual Mode to Built-in Editor

### Changed

- Upgrade Crates Ratatui & Tui-Textarea with breaking changes

### Fixed

- Release notes will be always generated in release GitHub action

## 0.4.0 - 2023-10-14

### Added

- Autosave Option for External Editor

### Fixed

- - Optimizations for size calculation for the popup size to fit the footer on almost each terminal size - Correcting the keybindings in the footer text
- Write configurations CLI argument creates needed directories

## 0.3.3 - 2023-10-08

### Added

- Scrollbar for keybindings Overview Popup
- Scrollbar to Journals Editor
- Scrollbar to Journals' list

### Fixed

- Release GitHub Action creates binaries for Linux, MacOs and Windows

## 0.3.2 - 2023-10-02

### Added

- Add installation instructions for Alpine Linux
- Unit Tests for UI Functions
- Unit Tests for the main App Logic

### Changed

- Migrate to Ratatui & Update Crossterm to 27

### Fixed

- Attach built binaries to the release
- Input Boxes Border Colors

## 0.3.1 - 2023-08-16

### Changed

- Optimization for the app main loop
- Release GitHub Action
- Replace panic with compile_error in build script

### Fixed

- Fix SQLite connection string path on Windows

## 0.3.0 - 2023-07-13

### Added

- Add package name to changelog assembly workflow
- Fuzzy Finder Demo
- Fuzzy Finder for Journals

### Changed

- Call Docker images of linters directly

### Fixed

- Fix Release action using MakeFile
- Prevent release generation in forks

## 0.2.0 - 2023-06-24

### Added

- Create Cleanup Cache GitHub Action
- Search Functions in Filter
- Select-Tags Popup in Create/Edit Journals Prompt
- Tags (Categories) for journal + Filter Function
- Wiki Documentation
- automatic version increment and CFF self-maintenance

### Changed

- Add Filter Keybindings To Main Footer
- Improvements On Release Action Pipeline
- Keep journals list in focus after closing the external editor
- Update app Preview in README

## 0.1.4 - 2023-06-11

### Added

- CITATION.cff
- Edit current journal content in external editor
- Export Import functions for multiple journals
- Export current journal's content
- Multi-selection for journals
- Release CD action
- Tabs and scrolling to help popup
- Configure changelog maintenance utilities

### Changed

- Add NetBSD
- Add section to install the dependency OpenSSL development package on Linux
- CI Improvements
- Enhance render loop
- Help popup improvements
- Make creating new entry more user-friendly postponing the validation at initialisation
- Option to Use Git Configured Editor as External editor
- [Documentation] Create README Badges
- bump baptiste0928/cargo-install to v2.1.0
- improve GHA linting speed dramatically
- settings Fixes & improvements

### Fixed

- Editor will be cleared after deleting entries if there are no entries left
- Export journal file extension
- Setting back-end path from CLI
- Synchronizing problems with sqlite back-end
- Fix changelog creation bugs
