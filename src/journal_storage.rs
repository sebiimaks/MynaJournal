use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use backend::journal::JournalBackend;

use crate::settings::{BackendType, Settings};

/// Check resolved paths, including directory aliases on case-insensitive filesystems.
pub fn is_within_directory(path: &std::path::Path, directory: &std::path::Path) -> bool {
    if path.starts_with(directory) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(expected) = std::fs::metadata(directory)
            && expected.is_dir()
        {
            return path.ancestors().any(|ancestor| {
                std::fs::metadata(ancestor).is_ok_and(|actual| {
                    actual.dev() == expected.dev() && actual.ino() == expected.ino()
                })
            });
        }
    }
    false
}

pub fn is_protection_file(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|name| {
        [
            ".myna-lock.json",
            ".myna-lock.pending.json",
            ".myna-lock.lease",
        ]
        .iter()
        .any(|suffix| {
            let bytes = name.as_encoded_bytes();
            bytes.len() >= suffix.len()
                && bytes[bytes.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
        })
    })
}

pub enum AuxiliaryFile {
    State,
    Log,
}

/// Check state and log writes against every configured backend, including inactive stores.
pub fn checked_auxiliary_path(
    path: &Path,
    settings: &Settings,
    mut protected: Vec<(PathBuf, bool)>,
    file: AuxiliaryFile,
) -> Result<PathBuf> {
    let (purpose, destination) = match file {
        AuxiliaryFile::State => ("app state", resolve_file_target(path)?),
        AuxiliaryFile::Log => ("log", resolve_destination(path)?),
    };
    anyhow::ensure!(
        !is_protection_file(&destination),
        "The {purpose} destination cannot be a journal protection file"
    );
    protect_storage_paths(settings, &mut protected)?;
    for (path, directory) in protected {
        // An unavailable, unused backend must not block a valid
        // unrelated path. The destination itself was fully resolved above.
        let Ok(path) = resolve_file_target(&path) else {
            continue;
        };
        #[cfg(unix)]
        let alias = {
            use std::os::unix::fs::MetadataExt;
            match (fs::metadata(&path), fs::metadata(&destination)) {
                (Ok(left), Ok(right)) => left.dev() == right.dev() && left.ino() == right.ino(),
                _ => false,
            }
        };
        #[cfg(not(unix))]
        let alias = false;
        anyhow::ensure!(
            destination != path
                && !(directory && is_within_directory(&destination, &path))
                && !alias,
            "The {purpose} destination must be separate from journal storage, protection files and configuration"
        );
    }
    Ok(destination)
}

pub fn protect_storage_paths(
    settings: &Settings,
    protected: &mut Vec<(PathBuf, bool)>,
) -> Result<()> {
    fn protect_store(protected: &mut Vec<(PathBuf, bool)>, path: &Path, directory: bool) {
        protected.push((path.to_owned(), directory));
        for suffix in [".lock", "-journal", "-wal", "-shm"] {
            let mut sidecar = path.as_os_str().to_os_string();
            sidecar.push(suffix);
            protected.push((PathBuf::from(sidecar), false));
        }
    }
    for kind in [
        #[cfg(feature = "json")]
        BackendType::Json,
        #[cfg(feature = "sqlite")]
        BackendType::Sqlite,
        #[cfg(feature = "file")]
        BackendType::File,
        #[cfg(feature = "vjournal")]
        BackendType::Vjournal,
    ] {
        let mut candidate = settings.clone();
        candidate.backend_type = Some(kind);
        let storage = backend(&candidate)?;
        protected.extend(
            storage
                .reserved_paths()
                .into_iter()
                .map(|path| (path, false)),
        );
        protect_store(
            protected,
            storage.path(),
            matches!(kind, BackendType::File | BackendType::Vjournal),
        );
        #[cfg(feature = "sqlite")]
        if matches!(kind, BackendType::Sqlite) {
            use path_absolutize::Absolutize;
            // SQLite resolves '..' before following links. Protect both interpretations.
            let opened = storage.path().absolutize()?;
            if opened != storage.path() {
                protect_store(protected, &opened, false);
            }
            if let Ok(target) = resolve_file_target(&opened)
                && target != opened
            {
                protect_store(protected, &target, false);
            }
        }
    }
    Ok(())
}

// A state symlink can intentionally point to a file that has not been created yet.
// Resolve the same aliases for journal files before comparing their destinations.
pub(crate) fn resolve_file_target(path: &Path) -> Result<PathBuf> {
    let mut path = path.to_owned();
    for _ in 0..40 {
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_symlink() => {
                let target = fs::read_link(&path)?;
                path.pop();
                path.push(target);
            }
            Ok(_) => return fs::canonicalize(path).map_err(Into::into),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return resolve_destination(&path);
            }
            Err(error) => return Err(error.into()),
        }
    }
    anyhow::bail!("Too many symbolic links in file path")
}

fn resolve_destination(path: &Path) -> anyhow::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::CurDir => continue,
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            _ => resolved.push(component.as_os_str()),
        }
        match fs::canonicalize(&resolved) {
            Ok(path) => resolved = path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                anyhow::ensure!(
                    fs::symlink_metadata(&resolved).is_err(),
                    "Path contains an unresolved symbolic link"
                );
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(resolved)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{ffi::OsString, os::unix::ffi::OsStringExt, path::PathBuf};

    #[test]
    fn protection_paths_do_not_require_unicode_filenames() {
        let path = PathBuf::from(OsString::from_vec(b"\xff.MYNA-LOCK.JSON".to_vec()));
        assert!(is_protection_file(&path));
    }

    #[test]
    fn directory_containment_follows_ancestor_identity() {
        let temporary = tempfile::tempdir().unwrap();
        let directory = temporary.path().join("entries");
        let alias = temporary.path().join("alias");
        std::fs::create_dir(&directory).unwrap();
        std::os::unix::fs::symlink(&directory, &alias).unwrap();
        assert!(is_within_directory(
            &alias.join("new/subdirectory/entry"),
            &directory
        ));
        assert!(!is_within_directory(
            &temporary.path().join("unrelated/entry"),
            &directory
        ));
    }

    #[test]
    fn directory_containment_respects_filesystem_case_sensitivity() {
        use std::os::unix::fs::MetadataExt;
        let temporary = tempfile::tempdir().unwrap();
        let directory = temporary.path().join("entries");
        let other_case = temporary.path().join("ENTRIES");
        std::fs::create_dir(&directory).unwrap();
        std::fs::create_dir_all(&other_case).unwrap();
        let original = std::fs::metadata(&directory).unwrap();
        let other = std::fs::metadata(&other_case).unwrap();
        let aliases = original.dev() == other.dev() && original.ino() == other.ino();
        assert_eq!(
            is_within_directory(&other_case.join("new/subdirectory/entry"), &directory),
            aliases
        );
    }
}

/// Resolve the actual storage, independently of profile preferences or UI state.
pub fn backend(settings: &Settings) -> Result<JournalBackend> {
    Ok(match settings.backend_type.unwrap_or_default() {
        #[cfg(feature = "json")]
        BackendType::Json => JournalBackend::Json(
            settings
                .json_backend
                .file_path
                .clone()
                .map_or_else(crate::settings::json_backend::get_default_json_path, Ok)?,
        ),
        #[cfg(feature = "sqlite")]
        BackendType::Sqlite => JournalBackend::Sqlite(
            settings
                .sqlite_backend
                .file_path
                .clone()
                .map_or_else(crate::settings::sqlite_backend::get_default_sqlite_path, Ok)?,
        ),
        #[cfg(feature = "file")]
        BackendType::File => JournalBackend::File(
            settings
                .file_backend
                .directory
                .clone()
                .map_or_else(crate::settings::file_backend::get_default_file_path, Ok)?,
            settings.file_backend.format,
        ),
        #[cfg(feature = "vjournal")]
        BackendType::Vjournal => {
            JournalBackend::Vjournal(settings.vjournal_backend.directory.clone().map_or_else(
                crate::settings::vjournal_backend::get_default_vjournal_path,
                Ok,
            )?)
        }
        #[allow(unreachable_patterns)]
        _ => anyhow::bail!("This build does not include the selected journal backend"),
    })
}
