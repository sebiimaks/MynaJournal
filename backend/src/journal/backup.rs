//! Inspect copied native records without opening a writable store or running migrations.

use super::*;

impl JournalBackend {
    /// Check the public header and marker on an isolated backup or restore snapshot.
    /// Only unlocking the journal can authenticate the contents.
    pub async fn validate_backup(&self) -> Result<()> {
        ensure!(
            !exists(&self.pending_path())?,
            "Backup contains an incomplete journal conversion"
        );
        let header = read_header(self)?;
        if let Some(header) = &header {
            check_armor(&header.wrapped_key, true).context("Invalid journal key in backup")?;
            preflight(self).context("Protected journal contains unreadable or unsupported data")?;
        }
        let mut check = ProtectionCheck {
            header: header.as_ref(),
            markers: 0,
        };
        if exists(self.path())? {
            match self {
                #[cfg(feature = "json")]
                Self::Json(path) => check.json(path)?,
                #[cfg(feature = "sqlite")]
                Self::Sqlite(path) => check.sqlite(path).await?,
                #[cfg(feature = "file")]
                Self::File(path, _) => {
                    for item in fs::read_dir(path)? {
                        if let Some(entry) = crate::file::read_backup_entry(&item?.path())? {
                            check.entry(&entry)?;
                        }
                    }
                }
                #[cfg(feature = "vjournal")]
                Self::Vjournal(path) => {
                    let mut calendar = crate::VjournalDataProvide::new(path.clone());
                    for entry in calendar.load_all_entries().await? {
                        check.entry(&entry)?;
                    }
                }
            }
        }
        ensure!(
            header.is_none() || check.markers == 1,
            "Protected journal data is missing or has no unique marker matching its key header"
        );
        Ok(())
    }
}

struct ProtectionCheck<'a> {
    header: Option<&'a Header>,
    markers: usize,
}

// Both callers enforce size limits before decoding. The age constructor reads
// only the header and nonce. Consume the remaining armor to check the footer.
fn check_armor(text: &str, password_wrapped: bool) -> Result<()> {
    let mut reader = age::armor::ArmoredReader::new(text.as_bytes());
    ensure!(
        age::Decryptor::new(&mut reader)?.is_scrypt() == password_wrapped,
        "Unexpected journal encryption method"
    );
    ensure!(
        std::io::copy(&mut reader, &mut std::io::sink())? > 16,
        "Missing encrypted journal payload"
    );
    Ok(())
}

fn check_plain(protection: Option<&EncryptedNote>) -> Result<()> {
    ensure!(
        protection.is_none_or(|note| !is_record_version(note.version)),
        "Protected journal data is missing its key header"
    );
    Ok(())
}

impl ProtectionCheck<'_> {
    fn entry(&mut self, entry: &Entry) -> Result<()> {
        let Some(header) = self.header else {
            return check_plain(entry.protection.as_ref());
        };
        let note = record_envelope(entry)?;
        ensure!(
            matches!(
                (header.version, note.version),
                (1, LEGACY_RECORD_VERSION) | (2, RECORD_VERSION)
            ),
            "Journal entry encryption version does not match its key header"
        );
        check_armor(&note.ciphertext, false)
            .context("Invalid encrypted journal entry in backup")?;
        self.markers += usize::from(is_marker(header, entry));
        Ok(())
    }

    #[cfg(feature = "json")]
    fn json(&mut self, path: &Path) -> Result<()> {
        if self.header.is_some() {
            for entry in crate::JsonDataProvide::new(path.to_owned()).read_backup()? {
                self.entry(&entry)?;
            }
            return Ok(());
        }
        let file = File::open(path)?;
        if file.metadata()?.len() == 0 {
            return Ok(());
        }
        // Plain backups may contain older arrays or opaque native metadata.
        let mut data: serde_json::Value = serde_json::from_reader(std::io::BufReader::new(file))?;
        let rows = match &mut data {
            serde_json::Value::Array(rows) => Some(rows),
            _ => data
                .get_mut("entries")
                .and_then(serde_json::Value::as_array_mut),
        };
        if let Some(rows) = rows {
            for row in rows {
                let note = row
                    .get_mut("protection")
                    .map(serde_json::Value::take)
                    .unwrap_or_default();
                check_plain(serde_json::from_value::<Option<EncryptedNote>>(note)?.as_ref())?;
            }
        }
        Ok(())
    }

    #[cfg(feature = "sqlite")]
    async fn sqlite(&mut self, path: &Path) -> Result<()> {
        use futures_util::TryStreamExt;
        use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

        let options = SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .immutable(true)
            .create_if_missing(false);
        let mut connection = SqliteConnection::connect_with(&options).await?;
        let has_protection: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('entries') WHERE name = 'protection')",
        )
        .fetch_one(&mut connection)
        .await?;
        if has_protection && self.header.is_some() {
            for entry in crate::SqliteDataProvide::read_entries(&mut connection, None).await? {
                self.entry(&entry)?;
            }
        } else if has_protection {
            let mut rows =
                sqlx::query_scalar::<_, Option<String>>("SELECT protection FROM entries")
                    .fetch(&mut connection);
            while let Some(row) = rows.try_next().await? {
                check_plain(
                    row.as_deref()
                        .map(serde_json::from_str)
                        .transpose()?
                        .as_ref(),
                )?;
            }
        }
        connection.close().await?;
        Ok(())
    }
}
