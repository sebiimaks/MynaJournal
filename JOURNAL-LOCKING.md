# Journal locking

Open a journal, press `!`, and choose **Security → Journal protection**. Press
`Enter`, confirm with `Y`, then enter and confirm a new password. Protection belongs to that journal's storage;
new journals inherit preferences but start without a journal password. Newly protected
journals use age’s post-quantum hybrid encryption (ML-KEM-768 + X25519).

The selector shows **Locked** at the right of a protected journal's row. Opening
it asks for its password before displaying entries. Pressing `q` from the journal
returns to the selector and closes its unlocked session. Normal Save, Discard and
Cancel choices still apply to unsaved edits. Exiting the process also discards the
session key. Saved entries remain encrypted while the journal is open.

After unlocking, the journal opens with **Hide details** enabled: entry titles,
tags and content are scrambled. Each reopening starts hidden again. The first
main-screen `Enter` dismisses the opening artwork and shows details, keeping the
current mode and list focus. Press `Enter` again to edit. `Ctrl-O` remains
available to hide or show details; later `Enter` presses preserve that choice.

Security also offers **Change journal password** while protection is enabled.
To remove protection, select **Journal protection** again and press `Enter`.
Both actions require the current password. Removing protection first asks for
confirmation because the native store becomes readable without a password.
There is no password recovery service.

Changing the password rewraps the existing journal key. It does not revoke old
key-header copies: someone with an earlier header and its password can still use
that journal key. Keep old headers and backups private, including after a password
change.

## Upgrading older encrypted journals

Existing X25519 journals still open with their current password; opening one does
not automatically rewrite it. **! → Security → Journal encryption** shows
**Legacy X25519** or **Post-quantum hybrid**.

To upgrade a legacy journal:

1. Save your edits, close the journal, and make a [native backup](BACKUPS.md).
   The backup must include both the native store and its `.myna-lock.json` header.
2. Reopen the journal and choose **! → Security → Upgrade journal encryption**.
3. Confirm the compatibility notice with `Y`, then enter the current password.
   The password stays the same.

The upgrade generates a fresh PQ hybrid journal key, re-encrypts all records into
an encrypted staging store, and verifies them before publishing the new store and
header. It uses the same recoverable conversion process as enabling protection;
reopen the journal after an interruption to recover. If recovery reports damage,
keep the store, header and all conversion files together for recovery.

The replacement store must be flushed to disk before its key header is published
or the original is removed. A failed flush stops the upgrade. Cleanup has its own
durable record outside the directories being deleted, so reopening can resume
after only some old files or staging files have been removed. Recovery checks the
retained journal and key header, then verifies the identity and contents of every
remaining file before removing any of them. Files added, replaced or edited in
place stop cleanup. Keep all remaining files together for manual recovery.

The cleanup record stores fingerprints without exposing filenames. Its 64 MiB
limit accommodates roughly one million files. Older cleanup records have only
whole-store checksums. If an older interrupted cleanup left a partially deleted
directory whose remaining files cannot be verified, recovery preserves it for
manual inspection.

The upgraded format requires MynaJournal 0.26.1 or newer. There is no downgrade action;
use your pre-upgrade backup in a separate profile if an older release is needed.
Old backups and previously copied ciphertext remain protected by their original
X25519 keys and are not made post-quantum secure by upgrading the live journal.
Keep them private. Make a new native backup after a successful upgrade.
Changing the password alone does not upgrade encryption.

## Existing locked entries

Enabling journal protection explicitly confirms replacement of individual entry
passwords with the journal password. If necessary, setup asks for each locked
entry's password, showing its title. Cancelling does not change stored entries
and relocks entries opened during setup. Save or discard any
unsaved edits and encrypted drafts before starting this conversion.

## Hide details

**Hide details: Ctrl-O** works in all journals, including unencrypted journals.
In protected journals it replaces Entry security; other journals offer both.
Press `Ctrl-O` again to reveal the same editor, selection and dialog state.
The shortcut works in normal, insert and visual modes, multi-selection and popups.
Hidden views replace word characters in entry titles, tags and content with random
characters of the same display width. Spaces, punctuation and layout stay intact;
dates, times, mood markers and journal prompts remain visible. Replacements stay
steady while you work and change when you turn Hide details on again.

You can continue editing while details are hidden. Only the word you are typing
is readable. Spaces, Enter and punctuation conceal it; apostrophes and hyphens
remain part of the word. Moving the cursor, changing panes or leaving edit mode
also conceals the word. Moving onto an existing word alone does not reveal it.
The original text is used for saving, selection and undo.

Open dialogs are covered and paused until you press `Ctrl-O` to show details.
This includes clipboard and export confirmation dialogs. Reveal details before
opening an external editor. Quitting still offers generic Save, Discard and Cancel
choices; individually encrypted unsaved drafts must be unlocked and saved or
explicitly discarded through Entry security before leaving.

This is a reversible screen-concealment control; it does not require the password
to reveal details. Word lengths, punctuation and the word being typed remain
observable. It does not encrypt data or change clipboard and export settings.
Close a protected journal when you need password protection. `Ctrl-H`
and Backspace keep their existing navigation and deletion behavior.

## Storage and privacy

All four backends remain supported: JSON, SQLite, plain-text/Markdown files and
iCalendar VJOURNAL. Protected native records contain age-encrypted payloads under
a randomly generated PQ hybrid journal key (or an X25519 key for journals that
have not yet been upgraded). The password protects that key using age's
scrypt password encryption. Entries include their full title, date, body, tags,
priority, mood, prompt and supported native metadata inside the encrypted payload.
An HMAC-SHA-256 check bound to the private journal key authenticates each record,
so knowing the public encryption recipient does not allow forged entries.
Native fields outside the payload are placeholders; file names no longer encode
the original entry date. Journal names, entry counts, filesystem sizes and file
modification times are not hidden.

The key header is stored beside the backend path with the suffix
`.myna-lock.json`. **Keep it with the journal data.** The native backup/restore
commands include it automatically, and moving a whole managed journal into
Deleted Journals retains it. An encrypted backup still needs the journal password.
Copying only a native JSON/database file or only the entry directory is insufficient.

**Config → Storage → Move journal** relocates the native data and key header
together, verifies them before updating the saved location, and retains the
originals as a recovery copy. It closes the journal; reopening the destination
requires the same password. Editing a storage path directly does not move the
header or entries and does not enable protection at an empty destination.

Conversion stages and verifies the native replacement before publication. An
interrupted conversion is detected rather than opened as an ordinary store.
Reopening attempts recovery; preserve all associated files if recovery reports
damage. Mixed or unsupported external directory contents are rejected rather than
silently removed. Older app versions cannot read protected journal records.

If conversion reports unrelated files, close the journal and move the named
non-entry files outside its storage folder, keeping them for later use. For
example, `.sync.ffs_db` is not a journal entry. Leave the app's empty
`.tui-journal.lock` file in place (the name uses a hyphen); it is supported during
conversion. Reopen the journal and try protection again. A conversion error
shows the blocking path and reason; use Up/Down to scroll and Enter/Esc to close
the error instead of repeating password setup.

Automatic system clipboard synchronization is disabled in protected journals.
Explicit clipboard copy/cut and plaintext exports ask for confirmation. External
editors are unavailable because they require a plaintext temporary file. Internal
editing, undo/redo, auto-title, word wrap and journal prompts remain available.

Protection cannot remove previously exported plaintext, older backups, filesystem
snapshots or recoverable disk blocks. Passwords and owned buffers are cleared where
the libraries permit, but protection does not promise resistance to process-memory
inspection, swap, terminal recording or a compromised operating system.
