use super::*;
use std::collections::BTreeSet;

pub(super) const MAX_PENDING_BYTES: usize = 64 * 1024 * 1024;
// Each SHA-256 fingerprint uses 64 hex characters, quotes and a separator.
// Reserve the entire old intent limit for the headers and other metadata.
pub(super) const MAX_CLEANUP_ITEMS: usize = (MAX_PENDING_BYTES - 32768) / 67;

impl Cleanup {
    fn targets(
        &self,
        backend: &JournalBackend,
        token: &str,
    ) -> [(PathBuf, Option<&CleanupIdentity>); 3] {
        [
            (
                sibling(backend.path(), &format!(".myna-previous-{token}")),
                self.previous.as_ref(),
            ),
            (transaction_directory(backend, token), self.work.as_ref()),
            (
                sibling(backend.path(), &format!(".myna-stage-{token}")),
                self.legacy_stage.as_ref(),
            ),
        ]
    }

    pub(super) fn capture(&mut self, backend: &JournalBackend, token: &str) -> Result<()> {
        let mut contents = BTreeSet::new();
        self.walk(backend, token, &mut Action::Capture(&mut contents))?;
        self.contents = Some(contents);
        Ok(())
    }

    pub(super) fn remove_verified(&self, backend: &JournalBackend, token: &str) -> Result<()> {
        let contents = self
            .contents
            .as_ref()
            .context("Missing journal cleanup inventory")?;
        // Check every target before unlinking anything. Check again at deletion
        // time and remove directories only when they are empty.
        self.walk(backend, token, &mut Action::Check(contents))?;
        self.walk(backend, token, &mut Action::Remove(contents))
    }

    fn walk(&self, backend: &JournalBackend, token: &str, action: &mut Action<'_>) -> Result<()> {
        for (path, expected) in self.targets(backend, token) {
            if let Some(identity) = CleanupIdentity::read(&path)? {
                ensure!(
                    Some(&identity) == expected,
                    "Journal cleanup target was replaced: {}",
                    path.display()
                );
                let parent = path.parent().context("Missing journal parent directory")?;
                action.visit(parent, &path, identity)?;
            }
        }
        Ok(())
    }
}

enum Action<'a> {
    Capture(&'a mut BTreeSet<String>),
    Check(&'a BTreeSet<String>),
    Remove(&'a BTreeSet<String>),
}

impl Action<'_> {
    fn visit(&mut self, parent: &Path, path: &Path, identity: CleanupIdentity) -> Result<()> {
        // Keep filenames out of the intent. Directory fingerprints cover the
        // directory itself, so removing one child never invalidates its siblings.
        let name = path.strip_prefix(parent)?.as_os_str().as_encoded_bytes();
        let mut hash = Sha256::new();
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name);
        hash.update(serde_json::to_vec(&identity)?);
        if !identity.directory {
            hash_path(path, &mut hash)?;
        }
        let fingerprint = format!("{:x}", hash.finalize());
        match self {
            Self::Capture(contents) => {
                ensure!(
                    contents.len() < MAX_CLEANUP_ITEMS,
                    "Journal cleanup inventory is too large"
                );
                contents.insert(fingerprint);
            }
            Self::Check(contents) | Self::Remove(contents) => {
                ensure!(
                    contents.contains(&fingerprint),
                    "Journal cleanup target changed: {}. Preserve the conversion files for manual recovery",
                    path.display()
                );
            }
        }
        if identity.directory {
            for child in fs::read_dir(path)? {
                let child = child?.path();
                if let Some(identity) = CleanupIdentity::read(&child)? {
                    self.visit(parent, &child, identity)?;
                }
            }
        }
        if matches!(self, Self::Remove(_)) {
            ensure!(
                CleanupIdentity::read(path)?.as_ref() == Some(&identity),
                "Journal cleanup target was replaced"
            );
            if identity.directory {
                fs::remove_dir(path)?;
            } else {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

// A migration may leave a native lock, an atomic JSON write or SQLite's
// temporary files beside the staged store.
pub(super) fn check_work_children(work: &Path) -> Result<()> {
    for item in fs::read_dir(work)? {
        let item = item?;
        let metadata = item.metadata()?;
        let known = match item.file_name().to_str() {
            Some("store") => metadata.is_file() || metadata.is_dir(),
            Some("store.lock") => metadata.is_file() && metadata.len() == 0,
            Some("owner.json" | "store-journal" | "store-wal" | "store-shm") => metadata.is_file(),
            Some(name) if name.starts_with(".tmp") => metadata.is_file(),
            _ => false,
        };
        ensure!(
            known,
            "Unexpected journal staging data. Preserve the conversion files for manual recovery"
        );
    }
    Ok(())
}

// V3 recorded root identities and whole-store hashes only. Upgrade an intact
// or already removed store before resuming. A nonempty partial store cannot
// safely be distinguished from one edited in place.
pub(super) fn upgrade_v3(backend: &JournalBackend, tx: &mut Transition) -> Result<()> {
    let cleanup = tx
        .cleanup
        .as_mut()
        .context("Missing journal cleanup record")?;
    cleanup.capture(backend, &tx.token)?;
    let [(previous, _), (work, _), (legacy_stage, _)] = cleanup.targets(backend, &tx.token);
    verify_legacy_store(&previous, tx.old_hash.as_ref())?;
    verify_legacy_store(&legacy_stage, tx.new_hash.as_ref())?;
    if exists(&work)? {
        check_work_children(&work)?;
        if exists(&work.join("owner.json"))? {
            validate_transaction_directory(&work, &tx.token)?;
        }
        verify_legacy_store(&work.join("store"), tx.new_hash.as_ref())?;
    }
    tx.version = 4;
    write_json(&backend.pending_path(), tx)
}

fn verify_legacy_store(path: &Path, expected: Option<&String>) -> Result<()> {
    ensure!(
        !exists(path)?
            || (path.is_dir() && fs::read_dir(path)?.next().is_none())
            || store_hash(path)?.as_ref() == expected,
        "Older journal cleanup target changed. Preserve the conversion files for manual recovery"
    );
    Ok(())
}
