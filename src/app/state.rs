use std::{fs, io::Write, path::Path};

use directories::BaseDirs;
use serde::{Deserialize, Serialize};

use super::*;

const STATE_FILE_NAME: &str = "state.json";
pub const DEFAULT_ENTRIES_LIST_PERCENTAGE: u16 = 30;
pub const MIN_ENTRIES_LIST_PERCENTAGE: u16 = 10;
pub const MAX_ENTRIES_LIST_PERCENTAGE: u16 = 60;

fn default_entries_list_percentage() -> u16 {
    DEFAULT_ENTRIES_LIST_PERCENTAGE
}

fn deserialize_entries_list_percentage<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct PercentageVisitor;

    impl serde::de::Visitor<'_> for PercentageVisitor {
        type Value = u16;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an integer pane percentage")
        }

        fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<u16, E> {
            Ok(value.clamp(
                MIN_ENTRIES_LIST_PERCENTAGE.into(),
                MAX_ENTRIES_LIST_PERCENTAGE.into(),
            ) as u16)
        }

        fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<u16, E> {
            Ok(value.clamp(
                MIN_ENTRIES_LIST_PERCENTAGE.into(),
                MAX_ENTRIES_LIST_PERCENTAGE.into(),
            ) as u16)
        }
    }

    deserializer.deserialize_any(PercentageVisitor)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppState {
    pub sorter: Sorter,
    pub full_screen: bool,
    #[serde(
        default = "default_entries_list_percentage",
        deserialize_with = "deserialize_entries_list_percentage"
    )]
    entries_list_percentage: u16,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            sorter: Sorter::default(),
            full_screen: false,
            entries_list_percentage: DEFAULT_ENTRIES_LIST_PERCENTAGE,
        }
    }
}

impl AppState {
    pub fn entries_list_percentage(&self) -> u16 {
        self.entries_list_percentage
    }

    pub fn set_entries_list_percentage(&mut self, percentage: u16) -> bool {
        let percentage = percentage.clamp(MIN_ENTRIES_LIST_PERCENTAGE, MAX_ENTRIES_LIST_PERCENTAGE);
        if self.entries_list_percentage == percentage {
            return false;
        }
        self.entries_list_percentage = percentage;
        true
    }

    pub fn load(settings: &Settings, context: Option<&ConfigContext>) -> anyhow::Result<Self> {
        let state_path = Self::checked_path(settings, context)?;
        // Retain the old state file and any unrelated contents when importing legacy state.
        if settings.app_state_dir.is_none() {
            Self::copy_legacy_state();
        }

        Ok(Self::read_existing(&state_path)?
            .map(|(state, _)| state)
            .unwrap_or_default())
    }

    fn read_existing(path: &Path) -> anyhow::Result<Option<(Self, fs::Permissions)>> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        anyhow::ensure!(metadata.is_file(), "App state must be a regular file");
        let file = File::open(path).context("Failed to open app state")?;
        let state = serde_json::from_reader(file)
            .context("The existing file is not valid app state and will be left untouched")?;
        Ok(Some((state, metadata.permissions())))
    }

    pub(crate) fn get_persist_path(settings: &Settings) -> anyhow::Result<PathBuf> {
        if let Some(path) = settings.app_state_dir.as_ref() {
            Ok(path.join(STATE_FILE_NAME))
        } else {
            Self::default_persist_dir().map(|dir| dir.join(STATE_FILE_NAME))
        }
    }

    pub(crate) fn checked_path(
        settings: &Settings,
        context: Option<&ConfigContext>,
    ) -> anyhow::Result<PathBuf> {
        let mut protected = Vec::new();
        if let Some(context) = context {
            protected.push((context.settings_path.clone(), false));
            protected.push((context.themes_path.clone(), true));
            if context.storage_overridden {
                // State links can change after the CLI override was applied.
                let text = match fs::read_to_string(&context.settings_path) {
                    Ok(text) => text,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                    Err(error) => return Err(error.into()),
                };
                let saved = Settings::from_config_text(&text, &context.settings_path)?;
                crate::journal_storage::protect_storage_paths(&saved, &mut protected)?;
            }
        }
        crate::journal_storage::checked_auxiliary_path(
            &Self::get_persist_path(settings)?,
            settings,
            protected,
            crate::journal_storage::AuxiliaryFile::State,
        )
    }

    pub fn save(&self, settings: &Settings, context: Option<&ConfigContext>) -> anyhow::Result<()> {
        let state_path = Self::checked_path(settings, context)?;
        // Loading can fall back to defaults. Only replace a recognised state file.
        let existing = Self::read_existing(&state_path)?;
        let parent = state_path
            .parent()
            .context("State file has no parent directory")?;
        fs::create_dir_all(parent)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(&mut staged, self)?;
        staged.flush()?;
        if let Some((_, permissions)) = existing.as_ref() {
            staged.as_file().set_permissions(permissions.clone())?;
        }
        staged.as_file().sync_all()?;
        if existing.is_some() {
            staged.persist(state_path)?;
        } else {
            staged.persist_noclobber(state_path)?;
        }

        Ok(())
    }

    /// Return the default path of the directory used to persist the application state.
    /// It uses the state directories on supported platforms falling back to the data directory.
    pub fn default_persist_dir() -> anyhow::Result<PathBuf> {
        BaseDirs::new()
            .map(|base_dirs| {
                base_dirs
                    .state_dir()
                    .unwrap_or_else(|| base_dirs.data_dir())
                    .join("myna-journal")
            })
            .context("Config file path couldn't be retrieved")
    }

    /// Import app state from the old data location without removing any source files.
    fn copy_legacy_state() {
        let Some(base_dirs) = BaseDirs::new() else {
            return;
        };
        let Some(state_dir) = base_dirs.state_dir() else {
            return;
        };
        let source = base_dirs
            .data_dir()
            .join("myna-journal")
            .join(STATE_FILE_NAME);
        let destination = state_dir.join("myna-journal").join(STATE_FILE_NAME);
        if let Err(error) = copy_legacy_state_file(&source, &destination) {
            log::error!("Importing legacy app state failed: {error:#}");
        }
    }
}

fn copy_legacy_state_file(source: &Path, destination: &Path) -> anyhow::Result<()> {
    match fs::symlink_metadata(destination) {
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let mut source = match fs::File::open(source) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let metadata = source.metadata()?;
    anyhow::ensure!(metadata.is_file(), "Legacy state is not a regular file");
    let parent = destination
        .parent()
        .context("State file has no parent directory")?;
    fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    std::io::copy(&mut source, &mut staged)?;
    staged.as_file().set_permissions(metadata.permissions())?;
    staged.flush()?;
    staged.as_file().sync_all()?;
    match staged.persist_noclobber(destination) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn state_defaults_to_the_myna_journal_directory() {
        assert_eq!(
            AppState::default_persist_dir()
                .unwrap()
                .file_name()
                .unwrap(),
            "myna-journal"
        );
    }

    #[test]
    fn legacy_state_import_preserves_source_and_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        let old_dir = dir.path().join("data/myna-journal");
        let destination = dir.path().join("state/myna-journal/state.json");
        fs::create_dir_all(&old_dir).unwrap();
        let source = old_dir.join("state.json");
        let content = serde_json::to_string(&AppState::default()).unwrap();
        fs::write(&source, &content).unwrap();
        fs::write(old_dir.join("journal.txt"), "keep this journal").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&source, fs::Permissions::from_mode(0o640)).unwrap();
        }

        copy_legacy_state_file(&source, &destination).unwrap();

        assert_eq!(fs::read_to_string(&destination).unwrap(), content);
        assert_eq!(fs::read_to_string(&source).unwrap(), content);
        assert_eq!(
            fs::read_to_string(old_dir.join("journal.txt")).unwrap(),
            "keep this journal"
        );
        assert_eq!(
            fs::metadata(&destination).unwrap().permissions(),
            fs::metadata(&source).unwrap().permissions()
        );
    }

    #[test]
    fn missing_legacy_state_leaves_other_files_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let old_dir = dir.path().join("data");
        let destination = dir.path().join("state/state.json");
        fs::create_dir(&old_dir).unwrap();
        fs::write(old_dir.join("keep"), "unrelated data").unwrap();

        copy_legacy_state_file(&old_dir.join("state.json"), &destination).unwrap();

        assert_eq!(
            fs::read_to_string(old_dir.join("keep")).unwrap(),
            "unrelated data"
        );
        assert!(!destination.parent().unwrap().exists());
    }

    #[test]
    fn legacy_state_import_never_replaces_existing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("old.json");
        let destination = dir.path().join("new.json");
        fs::write(&source, "old state").unwrap();
        fs::write(&destination, "new state").unwrap();

        copy_legacy_state_file(&source, &destination).unwrap();

        assert_eq!(fs::read_to_string(&source).unwrap(), "old state");
        assert_eq!(fs::read_to_string(&destination).unwrap(), "new state");
    }

    #[cfg(unix)]
    #[test]
    fn legacy_state_import_preserves_dangling_destination_symlink() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("old.json");
        let destination = dir.path().join("state.json");
        fs::write(&source, "old state").unwrap();
        symlink("missing.json", &destination).unwrap();

        copy_legacy_state_file(&source, &destination).unwrap();

        assert_eq!(
            fs::read_link(&destination).unwrap(),
            PathBuf::from("missing.json")
        );
        assert!(!dir.path().join("missing.json").exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), "old state");
    }

    #[test]
    fn missing_state_loads_default() {
        let dir = tempfile::Builder::new()
            .prefix("state-empty")
            .tempdir()
            .unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().to_path_buf()),
            ..Default::default()
        };

        let state = AppState::load(&settings, None).unwrap();

        assert!(!state.full_screen);
        assert_eq!(
            state.sorter.get_criteria(),
            Sorter::default().get_criteria()
        );
        assert!(matches!(state.sorter.order, SortOrder::Descending));
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::Builder::new()
            .prefix("state-save")
            .tempdir()
            .unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().to_path_buf()),
            ..Default::default()
        };
        let mut sorter = Sorter::default();
        sorter.set_criteria(vec![SortCriteria::Title]);
        sorter.order = SortOrder::Ascending;

        let state = AppState {
            sorter,
            full_screen: true,
            entries_list_percentage: 45,
        };

        state.save(&settings, None).unwrap();
        let loaded = AppState::load(&settings, None).unwrap();

        assert!(loaded.full_screen);
        assert_eq!(loaded.entries_list_percentage(), 45);
        assert_eq!(loaded.sorter.get_criteria(), &[SortCriteria::Title]);
        assert!(matches!(loaded.sorter.order, SortOrder::Ascending));
    }

    #[test]
    fn custom_dir_sets_path() {
        let settings = Settings {
            app_state_dir: Some(PathBuf::from("/tmp/custom-state")),
            ..Default::default()
        };

        let state_path = AppState::get_persist_path(&settings).unwrap();

        assert_eq!(state_path, PathBuf::from("/tmp/custom-state/state.json"));
    }

    #[test]
    fn invalid_state_survives_loading_and_saving_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };
        let path = dir.path().join("state.json");
        let contents = br#"{"entries":[]}"#;
        fs::write(&path, contents).unwrap();

        assert!(AppState::load(&settings, None).is_err());
        assert!(AppState::default().save(&settings, None).is_err());
        assert_eq!(fs::read(path).unwrap(), contents);
    }

    #[cfg(feature = "file")]
    #[test]
    fn state_cannot_create_files_in_a_journal_directory() {
        let dir = tempfile::tempdir().unwrap();
        let entries = dir.path().join("entries");
        let mut settings = Settings {
            app_state_dir: Some(entries.join("subdir")),
            ..Default::default()
        };
        settings.file_backend.directory = Some(entries.clone());

        assert!(AppState::load(&settings, None).is_err());
        assert!(AppState::default().save(&settings, None).is_err());
        assert!(!entries.exists());
    }

    #[cfg(all(unix, feature = "json"))]
    #[test]
    fn state_save_rechecks_links_to_journal_storage_after_loading() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let entries = dir.path().join("entries.json");
        let mut settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };
        settings.json_backend.file_path = Some(entries.clone());
        let state = AppState::load(&settings, None).unwrap();
        let state_path = dir.path().join("state.json");
        symlink("entries.json", &state_path).unwrap();
        assert!(state.save(&settings, None).is_err());
        assert!(!entries.exists());

        fs::write(&entries, "[]").unwrap();
        assert!(state.save(&settings, None).is_err());
        assert_eq!(fs::read(&entries).unwrap(), b"[]");
        assert!(state_path.is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn state_links_to_protection_files_are_rejected_before_creation() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };
        let header = dir.path().join("entries.myna-lock.json");
        std::os::unix::fs::symlink(&header, dir.path().join("state.json")).unwrap();
        assert!(AppState::default().save(&settings, None).is_err());
        assert!(!header.exists());
    }

    #[cfg(all(unix, feature = "json"))]
    #[test]
    fn state_rejects_missing_journal_targets_and_hard_link_aliases() {
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("entries.json");
        let state = dir.path().join("state.json");
        let mut settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };
        settings.json_backend.file_path = Some(journal.clone());
        std::os::unix::fs::symlink("state.json", &journal).unwrap();
        assert!(AppState::default().save(&settings, None).is_err());
        assert!(!state.exists());

        fs::remove_file(&journal).unwrap();
        fs::write(&journal, "[]").unwrap();
        fs::hard_link(&journal, &state).unwrap();
        let error = AppState::load(&settings, None).unwrap_err();
        assert!(error.to_string().contains("app state destination"));
        assert_eq!(fs::read(journal).unwrap(), b"[]");
    }

    #[test]
    fn legacy_state_keeps_default_pane_size() {
        let mut value = serde_json::to_value(AppState::default()).unwrap();
        value
            .as_object_mut()
            .unwrap()
            .remove("entries_list_percentage");
        let state: AppState = serde_json::from_value(value).unwrap();
        assert_eq!(state.entries_list_percentage(), 30);
    }

    #[test]
    fn stored_extreme_pane_sizes_are_clamped() {
        for (input, expected) in [(-500_i64, 10), (0, 10), (45, 45), (100_000, 60)] {
            let mut value = serde_json::to_value(AppState::default()).unwrap();
            value["entries_list_percentage"] = input.into();
            let state: AppState = serde_json::from_value(value).unwrap();
            assert_eq!(state.entries_list_percentage(), expected);
        }
    }

    #[cfg(unix)]
    #[test]
    fn save_preserves_state_symlink_and_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("actual.json");
        fs::write(&target, serde_json::to_vec(&AppState::default()).unwrap()).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
        symlink(&target, dir.path().join("state.json")).unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };
        let mut state = AppState::default();
        state.set_entries_list_percentage(45);
        state.save(&settings, None).unwrap();
        assert!(
            fs::symlink_metadata(dir.path().join("state.json"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(
            AppState::load(&settings, None)
                .unwrap()
                .entries_list_percentage(),
            45
        );
    }

    #[cfg(unix)]
    #[test]
    fn save_creates_missing_state_target_through_relative_symlinks() {
        use std::os::unix::fs::symlink;

        for chained in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir(dir.path().join("targets")).unwrap();
            let target = dir.path().join("targets/actual.json");
            if chained {
                symlink("actual.json", dir.path().join("targets/link.json")).unwrap();
            }
            let destination = if chained {
                "targets/link.json"
            } else {
                "targets/actual.json"
            };
            let state_path = dir.path().join("state.json");
            symlink(destination, &state_path).unwrap();
            let settings = Settings {
                app_state_dir: Some(dir.path().into()),
                ..Default::default()
            };
            let mut state = AppState::default();
            state.set_entries_list_percentage(45);

            state.save(&settings, None).unwrap();

            assert!(target.is_file());
            assert!(fs::symlink_metadata(&state_path).unwrap().is_symlink());
            assert_eq!(
                fs::read_link(&state_path).unwrap(),
                PathBuf::from(destination)
            );
            if chained {
                assert_eq!(
                    fs::read_link(dir.path().join("targets/link.json")).unwrap(),
                    PathBuf::from("actual.json")
                );
            }
            assert_eq!(
                AppState::load(&settings, None)
                    .unwrap()
                    .entries_list_percentage(),
                45
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn save_rejects_cyclic_state_symlinks_without_replacing_them() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("state.json");
        let other_path = dir.path().join("other.json");
        symlink("other.json", &state_path).unwrap();
        symlink("state.json", &other_path).unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };

        let error = AppState::default().save(&settings, None).unwrap_err();

        assert!(error.to_string().contains("Too many symbolic links"));
        assert_eq!(
            fs::read_link(state_path).unwrap(),
            PathBuf::from("other.json")
        );
        assert_eq!(
            fs::read_link(other_path).unwrap(),
            PathBuf::from("state.json")
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn failed_state_replacement_preserves_existing_target() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("state.json");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep"), "untouched").unwrap();
        let settings = Settings {
            app_state_dir: Some(dir.path().into()),
            ..Default::default()
        };
        assert!(AppState::default().save(&settings, None).is_err());
        assert_eq!(
            fs::read_to_string(target.join("keep")).unwrap(),
            "untouched"
        );
    }
}
