# MynaJournal

[![CI](https://github.com/sebiimaks/MynaJournal/actions/workflows/main.yml/badge.svg)](https://github.com/sebiimaks/MynaJournal/actions/workflows/main.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

MynaJournal is a terminal journal and notes app. Write with the built-in editor or
your own terminal editor, organize entries with tags, and keep your data in local
files or a database. Launch it with **`mjournal`**.

This is a fork of [TUI-Journal by Ammar Abou Zor](https://github.com/AmmarAbouZor/tui-journal).
It retains the original project's editor, search, filtering, sorting, undo/redo,
transfer tools and `auto_title` support, with the additions below. The upstream
project and its contributors are credited in [ATTRIBUTION.md](ATTRIBUTION.md).

**This fork has been tested on macOS and Debian only.** Hands-on testing covers
Apple Silicon Macs and Debian 12, including the Linux text console (TTY).
Debian packages have automated installation checks for amd64 and arm64.
Windows, other Linux distributions, and Intel Macs have not been validated for
this fork; upstream platform support should not be read as a testing claim here.

## What differs from TUI-Journal?

These are the main additions and changes in MynaJournal relative to its upstream
base, rather than a claim about every future upstream version:

| Area | MynaJournal changes |
| --- | --- |
| Editing | Editable soft word wrap, with cursor movement and selection following displayed rows while saved text keeps its original line breaks. |
| Layout | A resizable divider, controlled by keyboard, mouse dragging or configuration, with its position remembered. |
| Configuration | An in-app `!` panel for settings, storage paths, editor preferences, security, themes and layout. |
| Themes | A named theme list with activation, editing and creation. Only Tui (default) is bundled. |
| Storage | A fourth backend: one plain-text or Markdown file per entry, with YAML metadata and date/time filenames. JSON, SQLite and VJOURNAL remain available. |
| Privacy | Password protection for individual entries or whole journals across all four backends. Whole-journal protection encrypts titles and dates too and locks on close. Ctrl-O hides details in any open journal. |
| Entry dialogs | Priority is hidden by default and can be enabled without changing existing values. New titles are blank unless `auto_title` is configured. |
| Reflection | Optional Low, Average and High mood markers, with a saved random journal prompt shown at the top inside the content pane. |
| Interface | Clearer footer commands, an Entries heading, and period-separated list dates. |
| Linux console | Rendering, startup and exit fixes for Debian TTY sessions. |
| Distribution | The `mjournal` command, `myna-journal` default directories, Debian packages, and accessible bundled license notices. |

MynaJournal does not add network synchronization. All four backends operate on
local storage; an external program may manage a directory independently.

Mood and prompts are enabled by default and can be disabled under **Config →
Entries**. In the Mood row, use Left/Right and Space to choose Low `[-]`, Average
`[~]` or High `[+]`. Leaving all boxes unchecked is allowed. The new-entry prompt
question defaults to **Yes**; choose **No** to skip a prompt for that entry. Yes
with a selected mood creates one matching prompt; **Ctrl-G** hides or shows it.
Changing mood later keeps the original prompt. See [Configuration](CONFIGURATION.md)
for details.

A **Select Journal** dialog appears centred beneath the MynaJournal wordmark at
startup. **Personal** opens your existing notes. Use **n** to add a journal,
Up/Down and **Enter** to open one, or **d** to delete an added journal after
confirmation. Deleted journals move to **Deleted Journals** for recovery;
Personal is protected. Press **q** inside a journal to return to this selector;
press **q** again at the selector to close the app.
Each added journal has separate data, settings and state. See
[journal storage and recovery](CONFIGURATION.md#separate-journals) for details.

## Installation

Download binaries and `SHA256SUMS` from the
[latest release](https://github.com/sebiimaks/MynaJournal/releases/latest).
Release **0.26.2** provides a macOS Apple Silicon archive and Debian amd64/arm64
packages, alongside GitHub's source archives. Every binary includes all four
backends. Use the filenames that match the version you download.

If you already use TUI-Journal or an earlier `tjournal` build of this fork, read
[Upgrading from tjournal](#upgrading-from-tjournal) before first launch.

### macOS — Apple Silicon

Install through the [MynaJournal Homebrew tap](https://github.com/sebiimaks/homebrew-tap):

```sh
brew install sebiimaks/tap/myna-journal
mjournal
```

For later updates, close the app, then run `brew update` followed by
`brew upgrade myna-journal`. Upgrades preserve your journals and settings.
The tap checks for new stable releases daily; a new release may take up to a day
to appear. This formula currently supports Apple Silicon Macs only.

If you already installed `mjournal` manually, check `command -v mjournal` after
installing with Homebrew. An older copy in `~/.local/bin` may take precedence.
Verify `"$(brew --prefix myna-journal)/bin/mjournal" --version`, then move the old
executable to a backup location outside your PATH. Keep your data directories.

Alternatively, install the release archive manually:

Download `myna-journal_0.26.2_macos-arm64.tar.gz` and `SHA256SUMS` into the same
directory. In Terminal, change to that directory and verify the archive:

```sh
grep -F 'myna-journal_0.26.2_macos-arm64.tar.gz' SHA256SUMS | shasum -a 256 -c -
```

Close any running MynaJournal instance, then extract and install it for your user:

```sh
mkdir -p myna-journal-0.26.2
tar -xzf myna-journal_0.26.2_macos-arm64.tar.gz -C myna-journal-0.26.2
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/doc/myna-journal"
install -m 755 myna-journal-0.26.2/mjournal "$HOME/.local/bin/mjournal"
cp myna-journal-0.26.2/*.md myna-journal-0.26.2/LICENSE \
  myna-journal-0.26.2/THIRD_PARTY_NOTICES.txt "$HOME/.local/share/doc/myna-journal/"
export PATH="$HOME/.local/bin:$PATH"
mjournal --version
```

Add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` if that directory is
not already on your PATH. The release binary does not require Homebrew libraries.
The upstream TUI-Journal Homebrew formula installs the upstream app. You can keep
that installation while trying MynaJournal, but do not run both against the same
journal store.

To update a manual installation, repeat the binary installation with the new
archive. Replacing the executable does not remove your journals or settings.

### Debian

Check your architecture:

```sh
dpkg --print-architecture
```

Download the matching `.deb` and `SHA256SUMS`: for example,
`myna-journal_0.26.2-1_amd64.deb` for amd64 or
`myna-journal_0.26.2-1_arm64.deb` for arm64. From the download directory:

```sh
sha256sum --ignore-missing --check SHA256SUMS
sudo apt install ./myna-journal_0.26.2-1_amd64.deb
mjournal --version
```

Use the arm64 filename in the install command when appropriate. APT installs
runtime dependencies and the `/usr/bin/mjournal` command. The package replaces
the old `tui-journal` package and its `tjournal` command; it does not move or
delete journals or settings in your home directory.

To update, download and install the next release's matching package in the same
way. This project does not provide an APT repository, so `apt update` and
`apt upgrade` alone will not discover new GitHub releases.

Maintainers can build development packages for both architectures by running
the [Debian workflow](https://github.com/sebiimaks/MynaJournal/actions/workflows/deb.yml)
manually. These artifacts expire after seven days. Tagged releases publish
the packages separately on the Releases page.

## Upgrading from tjournal

The command changed from `tjournal` to `mjournal`, and default application
directories changed from `tui-journal` to `myna-journal`. The app does not
automatically migrate those directories or merge two stores.

1. Close the old app and back up its journals and configuration.
2. Copy each existing old default directory to the corresponding new location
   below, only if the destination does not already exist. Retain the old
   copies until you have checked the new installation. If both locations exist,
   choose which store to use instead of merging or overwriting them.
3. If your configuration contains explicit paths into an old default directory,
   update those paths to the new copies. Custom locations may remain unchanged.
4. Run `mjournal print-config` to inspect the effective paths, then launch
   `mjournal` and check your entries and settings.

| Contents | Debian default | macOS default |
| --- | --- | --- |
| Journal data | `<Documents>/myna-journal` | `~/Documents/myna-journal` |
| Settings and themes | `~/.config/myna-journal` | `~/Library/Application Support/myna-journal` |
| Saved pane/sort state | `~/.local/state/myna-journal` | `~/Library/Application Support/myna-journal` |
| Logs | `~/.cache/myna-journal` | `~/Library/Caches/myna-journal` |

The old location for each row uses `tui-journal` instead of `myna-journal`.
On macOS, settings and state share one directory, so one copy covers both.
Debian honors XDG directory overrides and the configured Documents folder; if
Documents is unavailable, the data default is `~/myna-journal`. Older Linux
installations may have `state.json` under `~/.local/share/tui-journal`; copy
that file to the new state directory only if there is no newer state file.
Logs are optional and may remain in the old cache directory.

Alternatively, keep the original data location and select it explicitly with
the configuration or backend path options described below. `--config` selects
settings only: it does not redirect unset backend paths to old journal data.

Existing plain stores and individually protected entries remain compatible with
the previous fork build.
Internal identifiers such as `tui_journal` and `X-TUI-JOURNAL-LOCKED` are retained
for compatibility; do not rename them inside journal files. Individually protected
entries require a note-locking-capable version of this fork. Whole-journal
protection uses a newer encrypted format that older versions cannot open; keep
its native data and `.myna-lock.json` key header together.

## Getting started

```sh
mjournal
```

1. Select **Personal** (or another journal) and press `Enter` to open it.
2. Press `n` in the Entries pane to create an entry. Type a title, use `Tab` to
   move through its optional mood, date/time, priority and comma-separated tags, then press
   `Enter` to confirm.
3. Press `Enter` to dismiss the opening artwork and preview the entry, then
   `Enter` again to edit its content. Type your note and press `Ctrl-S` to save it.
4. Press `Esc` to return to normal mode. Use `Tab` to move between panes.
5. Press `?` for the full help menu, `!` for configuration, or `q` to return to
   Select Journal. Press `q` at the selector to quit the app.
   The app prompts when an action would discard unsaved content.

Each time you open a journal, the right-hand entry pane shows the ASCII artwork
while you browse the entry list. Press `Enter` (or `Ctrl-M`) on the main screen
to reveal the selected entry and show details while keeping the current mode
and list focus. Moving through the list then previews entries normally; a later
`Enter` starts editing or unlocking as usual. Confirming a dialog does not
dismiss the artwork. The artwork also appears when the note pane is empty and
has enough room to display it.

Password-protected journals also start with **Hide details** enabled after
unlocking. The first main-screen `Enter` reveals the scrambled text as it
dismisses the artwork. `Ctrl-O` remains available to hide or show details;
subsequent `Enter` presses preserve that choice.

These shortcuts apply in normal mode, with the Entries pane focused where an
entry-list action is involved. In insertion mode, letters are ordinary text.

| Action | Key |
| --- | --- |
| Select previous/next entry | `Up` / `Down`, or `k` / `j` |
| Create an entry | `n` |
| Edit title, mood, date, tags or priority | `e` |
| Show or hide the saved journal prompt | `Ctrl-G` (also while typing) |
| Edit content | `Enter` or `Ctrl-M` |
| Save content | `Ctrl-S` while editing; `s` in normal mode |
| Use an external terminal editor | `y` from the list, or `Ctrl-Y` in normal mode |
| Open / reset the filter | `f` / `x` |
| Fuzzy find | `a` or `Shift-F` |
| Sort options | `o` |
| Entry security | `L` |
| Lock all open protected notes | `Ctrl-L` (also works while editing or in a popup) |
| Export this entry (body text or Day One) | `>` |
| Select multiple entries | `v`, then `Space` to select; `>` exports the selection |
| Reload storage after external changes | `Ctrl-R` in normal mode |
| Toggle the full-screen pane | `Ctrl-F` in normal mode |
| Help / configuration / return to journals | `?` / `!` / `q` |

Editing or deleting an entry clears pending redo actions for that entry.
You can still undo the change and redo changes to other entries. In multi-select, `q`
clears the selection and returns to browsing even when details are hidden.

A successful reload starts a fresh undo/redo history and clears multi-selection,
so earlier actions cannot change entries or metadata edited outside the app.
If reloading fails, the current entries and history are retained.

Content soft-wraps by default without inserting line breaks. Up/Down and page
navigation follow displayed rows; selections, copies and saved text keep the
original content. Disable **Word wrap** in Config → Editor to use horizontal
scrolling instead.

Use `Alt+,` to narrow the Entries pane and `Alt+.` to widen it, or drag the
divider with the left mouse button. Config → Layout provides the same setting.
The position is remembered on exit. Terminals may reserve some Alt/mouse
combinations; the configuration control remains available.

## Choosing storage

SQLite is the default. Choose a backend under `!` → **Storage**, save with
`Ctrl-S`, and close and reopen the journal when prompted. Changing a backend or
path does not move existing entries.

| Backend | Storage | Select for one launch |
| --- | --- | --- |
| SQLite | One `entries.db` database | `mjournal --sqlite-file-path /path/to/entries.db` |
| JSON | One `entries.json` file | `mjournal --json-file-path /path/to/entries.json` |
| File | One plain-text or `.md` file per entry | `mjournal --file-dir-path /path/to/entries` |
| VJOURNAL | iCalendar `.ics` files | `mjournal --vjournal-dir-path /path/to/journal` |

The File backend defaults to extensionless files named with local creation time,
for example `20261027_194218`. Select **Markdown** for new `.md` files. Each entry
has YAML front matter for its title, date, tags and identity; the editor shows
only the body. See [File backend](FILE-BACKEND.md) for the format and safeguards.

JSON journals with extra entry fields remain readable. To avoid losing those
fields, MynaJournal refuses writes to the whole journal. Keep an original copy
before converting custom fields to the supported format.

VJOURNAL storage can be placed in a directory managed by an external CalDAV
client. MynaJournal itself does not connect to a server or watch that directory.
Editing a title or priority preserves the original start time, time zone,
descriptions and recurrence rules.

To transfer entries between backends, use `v` to select entries and `>` to export
transfer JSON, then import it into the destination:

```sh
mjournal --file-dir-path /path/to/destination import-journals --path exported.json
```

Transfer JSON preserves common entry fields and protected-note ciphertext.
Exporting entries from a protected whole journal requires explicit confirmation
and produces plaintext; use native backups to retain whole-journal encryption.
Single-entry body exports contain only the body; they are not a complete backup.
Existing export files require confirmation before replacement. Export cannot
overwrite the active journal store, configuration, themes, or saved state.
An existing directory, or a path ending in `/`, receives a filename based on the
entry title; other paths specify the output file.

To export to **Day One or BlueCircle**, press `>` on an entry, or press `v`, select
entries with `Space` (`a` selects all), then press `>`. In the export dialog,
press `Tab` to choose **Day One ZIP**, set the destination, and press `Enter`. In Day One,
choose its JSON ZIP import option and select that file. **Day One JSON** produces
the same data without a ZIP wrapper for importers that accept a JSON file.
Suggested filenames follow the chosen format. A manually entered filename is
kept, and the dialog requires `.zip` or `.json` to match the selected format.
The format follows [Day One's published example](https://dayoneapp.com/guides/import-export/importing-data-from-json-files/).
In BlueCircle, choose **File → Import from Day One…** and select the ZIP or JSON
file. The ZIP contains `Journal.json`, so the default imported journal is named
**Journal**; choose an existing destination journal in the import dialog if preferred.

Titles become Markdown headings; a saved journal prompt appears as a labelled
quote below the title and above the original body, with a `prompt` tag added.
Entry dates and existing tags are included. Mood adds `mood:low`, `mood:average`
or `mood:high`; priority adds `MynaJournal priority: …`. Dates use UTC with
second precision. MynaJournal does not store an original timezone or
modification timestamp, so the export uses UTC and the
entry date for both timestamps. External attachments are not copied.

Day One exports are **unencrypted**, including ZIP files. Unlock all selected
protected entries first; exporting their readable contents requires confirmation.
If any selected entry is still locked, nothing is exported.
For several individually protected entries, temporarily disable **Config →
Security → Lock when leaving note**, unlock them, and export. Restore that
setting afterward and press `Ctrl-L` to relock the notes.

These exports are for transfer, rather than a complete MynaJournal backup.
Each export generates new entry identifiers, so importing overlapping exports
may create duplicates.
Exporting is entirely local and does not connect to Day One or upload entries.

Imports validate the whole batch before saving. JSON and SQLite commit the batch
atomically. File and VJOURNAL stores roll back ordinary publication failures;
an interruption or power loss between file writes can still leave a partial batch.

For a complete local backup with native metadata, settings and themes:

```sh
mjournal backup create /path/to/new-backup
mjournal backup restore /path/to/new-backup --to /path/to/new-profile
mjournal --config /path/to/new-profile/config
```

Both destinations must be new directories with existing parents. Restore verifies
checksums and creates a separate profile. Protected notes and journals stay
encrypted, including a protected journal's wrapped-key header. The backup's
configuration and other metadata remain readable. See [Backups and recovery](BACKUPS.md).

## Configuration, themes and entry protection

Press `!` to open configuration. Use `Tab` / `Shift-Tab` to change sections,
arrow keys to select an option, `Enter` to edit, and `Ctrl-S` to save. Settings
marked **restart required** apply on the next launch. See
[Configuration](CONFIGURATION.md) for the full reference and example TOML.

To change where a journal is stored, use **Storage → Move journal**. Choose a new
destination folder and confirm the preview. The app verifies the data and encryption
header before updating the path, keeps a recovery copy, and closes the journal for
reopening. Storage path fields only select a location; they do not migrate existing
entries or protection.

Under **General**, use **Show entry time** to show or hide the time beside each
entry's date. **Time format** offers `24h` (`30.10.2026 22:09`, the default) and
`12h` (`30.10.2026 10:09 pm`). These display preferences apply after saving and
use your local timezone. With time enabled, entry dialogs show an editable
**Date and Time** field in the selected format; otherwise they show **Date**.

**General → Date format** offers day-first dates with dots, dashes or slashes,
ISO dates (`yyyy-mm-dd`), and month-first dates (`mm/dd/yyyy`). The `default`
choice keeps dots in the entry list and dashes in entry dialogs and date titles.
An explicit choice applies to the list, newly opened entry dialogs and new
date-based titles. Existing titles and saved timestamps stay unchanged, and
recovered drafts retain the format in which they were entered.

Priority is hidden by default. Under **Entries**, enable **Show priority field**
to show it in the entry dialog. Existing priorities and the configured default for new entries are
preserved. **New-entry title mode** offers **None** (start blank), **Date**
(today's date), and **Custom text** (your saved text). Editing **Custom text**
selects that mode; switching modes preserves the text for later use. Save with
**Ctrl-S**. Entries still require a title before creation. Existing `auto_title`
configurations remain supported: a string supplies custom text, while
`auto_title = { kind = "date" }` supplies today's date.

Under **Appearance**, select a theme and press `Enter` or `a` to activate it,
`e` to edit it, or `n` to create a named copy. Only **Tui (default)** ships with
the app. The first interactive launch writes `themes/theme_tui.toml` beneath the
configuration directory and preserves existing files. The CLI also provides:

```sh
mjournal theme print-path
mjournal theme print-default
mjournal theme write-new Night Blue
```

Omit the name to create `theme_tui_custom.toml`, then `theme_tui_custom_01.toml`,
`theme_tui_custom_02.toml`, and so on. See [Themes](THEMES.md).

Press `L` to protect an entry with a password. Its title and date remain visible;
its body, tags, priority, mood, prompt and private metadata are encrypted. Press `Enter` on a
locked entry to unlock it. There is no password recovery. Automatic locking,
clipboard restrictions and export behavior are described in
[Note locking](NOTE-LOCKING.md).
`Ctrl-L` locks all open protected notes and retains unsaved protected changes as
encrypted in-memory drafts; unlock them again to save before quitting.

To protect an entire journal, use **! → Security → Journal protection**. Opening
it then requires its password, and closing it returns to a **Locked** row in the
journal selector. All saved entry fields remain encrypted while it is open.
Newly protected journals use age’s post-quantum hybrid encryption. Existing
X25519 journals stay readable and can be upgraded explicitly through
**! → Security → Upgrade journal encryption** after making a native backup.
See [upgrading encrypted journals](JOURNAL-LOCKING.md#upgrading-older-encrypted-journals).

**Hide details: Ctrl-O** works in every journal, including unencrypted journals.
It scrambles entry titles, tags and content while keeping dates and times visible.
You can keep typing with only the current word readable; spaces and punctuation
hide it again. Press `Ctrl-O` again to reveal details. This only changes the
display; it does not encrypt entries. Individual entry security remains available
with `L` in journals without whole-journal protection. See
[Hide details](JOURNAL-LOCKING.md#hide-details).

Useful terminal commands:

```sh
mjournal --help
mjournal print-config
mjournal --config /path/to/config-directory
mjournal licenses
```

## Building from source

Install a C compiler and [Rust through rustup](https://rustup.rs/). On macOS,
Apple's Command Line Tools provide the compiler (`xcode-select --install`). On
Debian, install `build-essential`, `git` and `pkg-config`.

Rust 1.92.0 is the minimum supported version. Release builds use **1.99.1**, which
matches the reviewed native-runtime notices:

```sh
rustup toolchain install 1.99.1
git clone --branch v0.26.2 --depth 1 https://github.com/sebiimaks/MynaJournal.git
cd MynaJournal
cargo +1.99.1 install --path . --locked
mjournal --version
```

Cargo normally installs the executable under `~/.cargo/bin`; ensure that
directory is on PATH. For a build without installation, run
`cargo +1.99.1 build --release --locked`; the binary is `target/release/mjournal`.
To compile one backend only, add `--no-default-features --features file`, using
`json`, `sqlite` or `vjournal` instead of `file` as needed.

On Debian, build a local package with:

```sh
sudo apt install dpkg-dev liblzma-dev
cargo +1.99.1 install cargo-deb --version '=3.8.0' --locked
cargo +1.99.1 deb --locked
sudo apt install ./target/debian/myna-journal_*.deb
```

For development, the main checks are `cargo test --locked`,
`cargo clippy --locked --all-targets --all-features -- -D warnings`, and
`cargo fmt --all -- --check`. Python 3.11 or newer runs the offline license check:
`python3 scripts/generate-notices.py --check`. See [license maintenance](licenses/README.md)
before distributing builds with changed dependencies or toolchains.

Changes to build inputs run Linux checks on stable Rust and Rust 1.92.0.
After a merge, CI skips the Rust builds if the same files passed on the pull
request. Direct pushes to `main` still run the checks. To test macOS before
release, run [CI](https://github.com/sebiimaks/MynaJournal/actions/workflows/main.yml)
manually. Tagged releases test macOS and build both Debian packages.

CI checks RustSec advisories when dependency or audit inputs change, weekly
and on demand. See [dependency security checks](security/README.md) for the
local command and the expiring exceptions that still require upstream fixes.

## Contributions and attribution

Open an issue to discuss a proposed change before implementing it.
Contribution guidelines do not add conditions to the MIT license.

Thanks to Ammar Abou Zor and the TUI-Journal contributors, including Samuel K.
Norton's inherited `auto_title` and editor improvements. The interface uses
[Ratatui](https://github.com/ratatui/ratatui) and
[ratatui-textarea](https://github.com/ratatui/ratatui-textarea), which continues
[tui-textarea](https://github.com/rhysd/tui-textarea); SQLite support uses
[SQLx](https://github.com/launchbadge/sqlx). See [Attribution](ATTRIBUTION.md) for
the full provenance record, including the AI-generated Myna artwork.

MynaJournal retains TUI-Journal's [MIT license](LICENSE) and original copyright
notice. Dependencies retain their respective licenses. Keep `LICENSE`,
`ATTRIBUTION.md` and [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) with
redistributions. The executable embeds these documents (`mjournal licenses`),
and Debian packages install them under `/usr/share/doc/myna-journal/`.
