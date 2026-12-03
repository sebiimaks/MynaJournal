use anyhow::{Context, Result, ensure};
use backend::datetime::{Datelike, SecondsFormat, Timelike};
use backend::{DataProvider, Entry, Mood};
use rand::RngCore;
use serde::Serialize;
use zeroize::Zeroize;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::{App, ExportTarget};

// Shape follows the sample linked by Day One's JSON import documentation.
// Use a text-only export. Original time zones and modification dates are not
// recorded, so use UTC and the entry date as the documented import fallback.
#[derive(Serialize)]
struct DayOneJournal {
    metadata: Metadata,
    entries: Vec<DayOneEntry>,
}

#[derive(Serialize)]
struct Metadata {
    version: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DayOneEntry {
    uuid: String,
    creation_date: String,
    modified_date: String,
    time_zone: &'static str,
    text: String,
    tags: Vec<String>,
    starred: bool,
    is_pinned: bool,
    is_all_day: bool,
    duration: u32,
}

impl Drop for DayOneEntry {
    fn drop(&mut self) {
        self.text.zeroize();
        self.tags.zeroize();
    }
}

impl DayOneEntry {
    fn from_entry(entry: &Entry) -> Result<Self> {
        ensure!(
            (1..=9999).contains(&entry.date.year()) && entry.date.nanosecond() < 1_000_000_000,
            "Day One export requires dates between years 1 and 9999 without leap seconds"
        );
        // A new UUID for each exported entry avoids collisions between backends,
        // journals, restored entries, and repeated local numeric IDs. Importing
        // another export of the same entries may therefore create duplicates.
        let mut uuid = [0u8; 16];
        rand::rngs::OsRng
            .try_fill_bytes(&mut uuid)
            .context("Could not generate Day One entry identifiers")?;
        uuid[6] = (uuid[6] & 0x0f) | 0x40;
        uuid[8] = (uuid[8] & 0x3f) | 0x80;

        let mut text = String::new();
        if !entry.title.is_empty() {
            text.push_str("# ");
            append_markdown_title(&mut text, &entry.title);
            text.push_str("\n\n");
        }
        let mut tags = entry.tags.clone();
        if let Some(mood) = entry.mood {
            let tag = match mood {
                Mood::Low => "mood:low",
                Mood::Average => "mood:average",
                Mood::High => "mood:high",
            };
            add_tag(&mut tags, tag.to_owned());
        }
        if let Some(priority) = entry.priority {
            add_tag(&mut tags, format!("MynaJournal priority: {priority}"));
        }
        if let Some(prompt) = &entry.journal_prompt {
            add_tag(&mut tags, "prompt".to_owned());
            text.push_str("Journal prompt:\n\n");
            for (index, line) in prompt.text.split('\n').enumerate() {
                if index > 0 {
                    text.push('\n');
                }
                text.push_str("> ");
                text.push_str(line);
            }
            if !entry.content.is_empty() {
                text.push_str("\n\n---\n\n");
            }
        }
        text.push_str(&entry.content);

        Ok(Self {
            uuid: uuid.iter().map(|byte| format!("{byte:02X}")).collect(),
            creation_date: entry.date.to_rfc3339_opts(SecondsFormat::Secs, true),
            modified_date: entry.date.to_rfc3339_opts(SecondsFormat::Secs, true),
            time_zone: "UTC",
            text,
            tags,
            starred: false,
            is_pinned: false,
            is_all_day: false,
            duration: 0,
        })
    }
}

fn add_tag(tags: &mut Vec<String>, tag: String) {
    if !tags.contains(&tag) {
        tags.push(tag);
    }
}

fn append_markdown_title(escaped: &mut String, title: &str) {
    for character in title.chars() {
        match character {
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '<' | '>' | '#' | '!' | '|' | '&'
            | '~' => {
                escaped.push('\\');
                escaped.push(character);
            }
            '\n' | '\r' => escaped.push(' '),
            _ => escaped.push(character),
        }
    }
}

impl<D: DataProvider> App<D> {
    pub(crate) fn export_day_one(
        &self,
        target: ExportTarget,
        entry_id: Option<u32>,
        zipped: bool,
    ) -> Result<()> {
        self.validate_export_target(&target)?;
        let expected = entry_id.map_or(self.selected_entries.len(), |_| 1);
        ensure!(expected > 0, "Select at least one entry to export");
        let mut selected: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| {
                entry_id.map_or_else(
                    || self.selected_entries.contains(&entry.id),
                    |id| id == entry.id,
                )
            })
            .collect();
        ensure!(
            selected.len() == expected,
            "A selected entry is no longer available; select entries again"
        );
        selected.sort_unstable_by_key(|entry| entry.id);

        // Read the saved app snapshot without reloading a provider's write
        // baseline. Filters must not discard previously selected entries.
        let mut entries = Vec::with_capacity(selected.len());
        for stored in selected {
            let entry = if stored.protection.is_some() {
                let session = self.security.sessions.get(&stored.id).context(
                    "Unlock every selected entry before exporting to Day One; no entries were exported",
                )?;
                ensure!(
                    session.entry.protection == stored.protection,
                    "A protected entry changed; reopen it before exporting"
                );
                &session.entry
            } else {
                stored
            };
            entries.push(DayOneEntry::from_entry(entry)?);
        }
        let journal = DayOneJournal {
            metadata: Metadata { version: "1.0" },
            entries,
        };

        // Both formats use the same private, atomic destination writer. ZIP
        // streams straight to its staged file, without a plaintext JSON sidecar.
        target.write(|file| {
            if zipped {
                let mut archive = ZipWriter::new(file);
                archive.start_file(
                    "Journal.json",
                    SimpleFileOptions::default()
                        .compression_method(CompressionMethod::Stored)
                        .unix_permissions(0o600),
                )?;
                serde_json::to_writer_pretty(&mut archive, &journal)?;
                archive.finish()?;
            } else {
                serde_json::to_writer_pretty(file, &journal)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
