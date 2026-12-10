use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow, bail, ensure};
use clap::ValueEnum;
use directories::{BaseDirs, UserDirs};
use serde::{Deserialize, Serialize};

use crate::app::state::AppState;

#[cfg(feature = "file")]
use self::file_backend::{FileBackend, get_default_file_path};
#[cfg(feature = "json")]
use self::json_backend::{JsonBackend, get_default_json_path};
#[cfg(feature = "sqlite")]
use self::sqlite_backend::{SqliteBackend, get_default_sqlite_path};
#[cfg(feature = "vjournal")]
use self::vjournal_backend::{VjournalBackend, get_default_vjournal_path};
use self::{auto_title::AutoTitle, export::ExportSettings, external_editor::ExternalEditor};

#[cfg(feature = "file")]
pub mod file_backend;
#[cfg(feature = "json")]
pub mod json_backend;
#[cfg(feature = "sqlite")]
pub mod sqlite_backend;
#[cfg(feature = "vjournal")]
pub mod vjournal_backend;

mod auto_title;
mod date_format;
pub mod document;
mod export;
mod external_editor;
mod security;
pub use date_format::DateFormat;
pub use security::SecuritySettings;

#[derive(Debug, Clone)]
pub struct ConfigContext {
    pub journal_name: Option<String>,
    pub return_to_journals: bool,
    /// Explicit launch paths must not be silently rewritten by a move.
    pub storage_overridden: bool,
    pub settings_path: PathBuf,
    pub themes_path: PathBuf,
    pub active_theme_id: Option<String>,
    pub theme_warning: Option<String>,
    pub launch_details: Vec<String>,
}

const DEFAULT_SCROLL_PER_PAGE: usize = 5;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Settings {
    #[serde(default)]
    pub security: SecuritySettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default)]
    pub export: ExportSettings,
    #[serde(default)]
    pub backend_type: Option<BackendType>,
    #[serde(default, deserialize_with = "external_editor::deserialize_config")]
    pub external_editor: ExternalEditor,
    #[cfg(feature = "json")]
    #[serde(default)]
    pub json_backend: JsonBackend,
    #[cfg(feature = "sqlite")]
    #[serde(default)]
    pub sqlite_backend: SqliteBackend,
    #[cfg(feature = "vjournal")]
    #[serde(default)]
    pub vjournal_backend: VjournalBackend,
    #[cfg(feature = "file")]
    #[serde(default)]
    pub file_backend: FileBackend,
    #[serde(default)]
    pub default_journal_priority: Option<u32>,
    #[serde(default = "default_show_entry_priority")]
    pub show_entry_priority: bool,
    #[serde(default = "default_enabled")]
    pub show_entry_mood: bool,
    #[serde(default = "default_enabled")]
    pub journal_prompts: bool,
    #[serde(default)]
    pub auto_title: Option<AutoTitle>,
    /// Remembered custom title when auto_title is disabled or uses the date.
    #[serde(default)]
    pub custom_title: Option<String>,
    #[serde(default)]
    pub scroll_per_page: Option<usize>,
    #[serde(default)]
    pub sync_os_clipboard: bool,
    #[serde(default = "default_editor_word_wrap")]
    pub editor_word_wrap: bool,
    #[serde(default = "default_history_limit")]
    /// Set the maximum size of the history stacks (undo & redo) size.
    pub history_limit: usize,
    #[serde(default = "default_colored_tags")]
    pub colored_tags: bool,
    #[serde(default)]
    /// Sets the visibility options for the datum of journals when rendered in entries list.
    pub datum_visibility: DatumVisibility,
    #[serde(default)]
    pub date_format: DateFormat,
    #[serde(default = "default_show_entry_time")]
    pub show_entry_time: bool,
    #[serde(default)]
    pub entry_time_format: EntryTimeFormat,
    /// Overwrite the path for the directory used to persist the app state.
    pub app_state_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            security: Default::default(),
            theme: None,
            export: Default::default(),
            backend_type: Default::default(),
            external_editor: Default::default(),
            #[cfg(feature = "json")]
            json_backend: Default::default(),
            #[cfg(feature = "sqlite")]
            sqlite_backend: Default::default(),
            #[cfg(feature = "vjournal")]
            vjournal_backend: Default::default(),
            #[cfg(feature = "file")]
            file_backend: Default::default(),
            default_journal_priority: Default::default(),
            show_entry_priority: default_show_entry_priority(),
            show_entry_mood: true,
            journal_prompts: true,
            auto_title: Default::default(),
            custom_title: None,
            scroll_per_page: Default::default(),
            sync_os_clipboard: Default::default(),
            editor_word_wrap: default_editor_word_wrap(),
            history_limit: default_history_limit(),
            colored_tags: default_colored_tags(),
            datum_visibility: Default::default(),
            date_format: Default::default(),
            show_entry_time: default_show_entry_time(),
            entry_time_format: Default::default(),
            app_state_dir: Default::default(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, ValueEnum, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
/// Represents the visibility options for the datum of journals when rendered in entries list.
pub enum DatumVisibility {
    #[default]
    /// Render the datum in entry list.
    Show,
    /// Hide the datum without providing an extra empty line if `priority` filed for the entry is
    /// empty too.
    Hide,
    /// Hide the datum providing an extra empty line if `priority` filed for the entry is empty.
    EmptyLine,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, Clone, Copy, Default)]
pub enum EntryTimeFormat {
    #[default]
    #[serde(rename = "24h")]
    TwentyFourHour,
    #[serde(rename = "12h")]
    TwelveHour,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, ValueEnum, Clone, Copy, Default)]
pub enum BackendType {
    #[cfg_attr(all(feature = "json", not(feature = "sqlite")), default)]
    Json,
    #[cfg_attr(feature = "sqlite", default)]
    Sqlite,
    #[cfg_attr(
        all(feature = "vjournal", not(feature = "json"), not(feature = "sqlite")),
        default
    )]
    Vjournal,
    #[cfg_attr(
        all(
            feature = "file",
            not(feature = "json"),
            not(feature = "sqlite"),
            not(feature = "vjournal")
        ),
        default
    )]
    File,
}

const fn default_history_limit() -> usize {
    10
}

const fn default_editor_word_wrap() -> bool {
    true
}

const fn default_enabled() -> bool {
    true
}

const fn default_show_entry_priority() -> bool {
    false
}

const fn default_show_entry_time() -> bool {
    true
}

const fn default_colored_tags() -> bool {
    true
}

impl Settings {
    pub async fn new(custom_config_dir: Option<PathBuf>) -> anyhow::Result<Self> {
        let config_file = Self::file_path(custom_config_dir)?;
        let text = if config_file.exists() {
            tokio::fs::read_to_string(&config_file)
                .await
                .map_err(|err| anyhow!("Failed to load configuration file. Error infos: {err}"))?
        } else {
            String::new()
        };
        Self::from_config_text(&text, &config_file)
    }

    pub fn from_config_text(text: &str, path: &Path) -> anyhow::Result<Self> {
        let mut settings = toml::from_str(text)
            .map_err(|err| anyhow!("Failed to read configuration file. Error infos: {err}"))?;
        crate::journals::apply_profile_defaults(&mut settings, path)?;
        Ok(settings)
    }

    pub fn file_path(custom_config_dir: Option<PathBuf>) -> anyhow::Result<PathBuf> {
        let config_file = if let Some(path) = custom_config_dir {
            ensure!(
                path.exists(),
                "Provided custom directory doesn't exit. Path: {}",
                path.display()
            );

            // Accept path configuration file for backward compatibility.
            if path.is_file() {
                path
            } else if path.is_dir() {
                settings_file_path(&path)
            } else {
                bail!("Provided configuration files is nighter file nor directory");
            }
        } else {
            let default_dir = settings_default_dir_path()?;
            settings_file_path(&default_dir)
        };

        Ok(std::path::absolute(config_file)?)
    }

    pub fn get_as_text(&mut self) -> anyhow::Result<String> {
        self.complete_missing_options()?;

        toml::to_string(&self)
            .map_err(|err| anyhow!("Settings couldn't be serialized\nError info: {}", err))
    }

    pub fn complete_missing_options(&mut self) -> anyhow::Result<()> {
        // This check is to ensure that all added fields to settings struct are considered here
        #[cfg(debug_assertions)]
        let Settings {
            security: _,
            theme: _,
            backend_type: _,
            #[cfg(feature = "json")]
                json_backend: _,
            #[cfg(feature = "sqlite")]
                sqlite_backend: _,
            #[cfg(feature = "vjournal")]
                vjournal_backend: _,
            #[cfg(feature = "file")]
                file_backend: _,
            export: _,
            external_editor: _,
            default_journal_priority: _,
            show_entry_priority: _,
            show_entry_mood: _,
            journal_prompts: _,
            auto_title: _,
            custom_title: _,
            scroll_per_page: _,
            sync_os_clipboard: _,
            editor_word_wrap: _,
            history_limit: _,
            colored_tags: _,
            datum_visibility: _,
            date_format: _,
            show_entry_time: _,
            entry_time_format: _,
            app_state_dir: _,
        } = self;

        if self.backend_type.is_none() {
            self.backend_type = Some(BackendType::default());
        }

        #[cfg(feature = "json")]
        if self.json_backend.file_path.is_none() {
            self.json_backend.file_path = Some(get_default_json_path()?)
        }

        #[cfg(feature = "sqlite")]
        if self.sqlite_backend.file_path.is_none() {
            self.sqlite_backend.file_path = Some(get_default_sqlite_path()?)
        }

        #[cfg(feature = "vjournal")]
        if self.vjournal_backend.directory.is_none() {
            self.vjournal_backend.directory = Some(get_default_vjournal_path()?)
        }

        #[cfg(feature = "file")]
        if self.file_backend.directory.is_none() {
            self.file_backend.directory = Some(get_default_file_path()?)
        }

        if self.scroll_per_page.is_none() {
            self.scroll_per_page = Some(DEFAULT_SCROLL_PER_PAGE);
        }

        if self.app_state_dir.is_none() {
            self.app_state_dir = Some(AppState::default_persist_dir()?);
        }

        Ok(())
    }

    pub fn get_scroll_per_page(&self) -> usize {
        self.scroll_per_page.unwrap_or(DEFAULT_SCROLL_PER_PAGE)
    }
}

pub fn settings_default_dir_path() -> anyhow::Result<PathBuf> {
    BaseDirs::new()
        .map(|base_dirs| base_dirs.config_dir().join("myna-journal"))
        .context("Config directory path couldn't be retrieved")
}

fn settings_file_path(config_dir: &Path) -> PathBuf {
    config_dir.join("config.toml")
}

fn get_default_data_dir() -> anyhow::Result<PathBuf> {
    UserDirs::new()
        .map(|user_dirs| {
            user_dirs
                .document_dir()
                .unwrap_or(user_dirs.home_dir())
                .join("myna-journal")
        })
        .context("Default entries directory path couldn't be retrieved")
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::auto_title::ComputedKind;
    use super::*;
    use tempfile::{Builder, TempDir};

    fn config_dir_with(content: &str) -> TempDir {
        let dir = Builder::new().prefix("settings").tempdir().unwrap();
        fs::write(dir.path().join("config.toml"), content).unwrap();
        dir
    }

    #[test]
    fn default_config_and_journal_directories_use_myna_journal() {
        assert_eq!(
            settings_default_dir_path().unwrap().file_name().unwrap(),
            "myna-journal"
        );
        assert_eq!(
            get_default_data_dir().unwrap().file_name().unwrap(),
            "myna-journal"
        );
    }

    #[tokio::test]
    async fn loads_default_without_config() {
        let dir = Builder::new().prefix("settings-empty").tempdir().unwrap();

        let settings = Settings::new(Some(dir.path().to_path_buf())).await.unwrap();

        assert_eq!(settings.backend_type, None);
        assert_eq!(settings.scroll_per_page, None);
        assert_eq!(settings.history_limit, 10);
        assert!(settings.colored_tags);
    }

    #[tokio::test]
    async fn reads_direct_file_path() {
        let dir = Builder::new().prefix("settings-file").tempdir().unwrap();
        let config_path = dir.path().join("legacy.toml");
        fs::write(&config_path, "scroll_per_page = 9\nhistory_limit = 4\n").unwrap();

        let settings = Settings::new(Some(config_path)).await.unwrap();

        assert_eq!(settings.scroll_per_page, Some(9));
        assert_eq!(settings.history_limit, 4);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn custom_config_keeps_parent_components_after_a_symlink() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("real/child")).unwrap();
        fs::write(dir.path().join("real/config.toml"), "history_limit = 23").unwrap();
        fs::write(dir.path().join("config.toml"), "history_limit = 7").unwrap();
        symlink(dir.path().join("real/child"), dir.path().join("linked")).unwrap();
        let path = dir.path().join("linked/../config.toml");
        let settings = Settings::new(Some(path.clone())).await.unwrap();
        assert_eq!(settings.history_limit, 23);
        let destination = Settings::file_path(Some(path)).unwrap();
        assert_eq!(
            fs::canonicalize(destination).unwrap(),
            fs::canonicalize(dir.path().join("real/config.toml")).unwrap()
        );
    }

    #[tokio::test]
    async fn reads_directory_config() {
        let dir = config_dir_with(
            r#"
scroll_per_page = 7
datum_visibility = "empty_line"
"#,
        );

        let settings = Settings::new(Some(dir.path().to_path_buf())).await.unwrap();

        assert_eq!(settings.scroll_per_page, Some(7));
        assert_eq!(settings.datum_visibility, DatumVisibility::EmptyLine);
    }

    #[tokio::test]
    async fn missing_custom_path_errors() {
        let parent = Builder::new().prefix("settings-missing").tempdir().unwrap();
        let path = parent.path().join("nonexistent");

        let err = Settings::new(Some(path)).await.unwrap_err();

        assert!(
            err.to_string()
                .contains("Provided custom directory doesn't exit")
        );
    }

    #[test]
    fn external_editor_accepts_string() {
        let settings: Settings = toml::from_str(r#"external_editor = "nvim""#).unwrap();

        assert_eq!(settings.external_editor.command, Some(String::from("nvim")));
        assert!(!settings.external_editor.auto_save);
        assert_eq!(settings.external_editor.temp_file_extension, "txt");
    }

    #[test]
    fn external_editor_accepts_struct() {
        let settings: Settings = toml::from_str(
            r#"
[external_editor]
command = "helix"
auto_save = true
temp_file_extension = "md"
"#,
        )
        .unwrap();

        assert_eq!(
            settings.external_editor.command,
            Some(String::from("helix"))
        );
        assert!(settings.external_editor.auto_save);
        assert_eq!(settings.external_editor.temp_file_extension, "md");
    }

    #[test]
    fn external_editor_partial_tables_and_legacy_strings_preserve_defaults() {
        for config in [
            "external_editor = {}",
            "external_editor = { future_option = true }",
        ] {
            let settings: Settings = toml::from_str(config).unwrap();
            assert_eq!(settings.external_editor.command, None);
            assert!(!settings.external_editor.auto_save);
            assert_eq!(settings.external_editor.temp_file_extension, "txt");
        }

        for command in ["", "nvim -f", "éditeur --wait"] {
            let encoded = toml::Value::String(command.to_owned());
            let settings: Settings =
                toml::from_str(&format!("external_editor = {encoded}")).unwrap();
            assert_eq!(settings.external_editor.command.as_deref(), Some(command));
            assert!(!settings.external_editor.auto_save);
            assert_eq!(settings.external_editor.temp_file_extension, "txt");
        }
    }

    #[test]
    fn external_editor_rejects_non_string_non_table_and_invalid_field_types() {
        for value in [
            "true",
            "42",
            "[]",
            "[\"vim\", true, \"md\"]",
            "{ command = 42 }",
            "{ auto_save = \"yes\" }",
            "{ temp_file_extension = false }",
        ] {
            assert!(
                toml::from_str::<Settings>(&format!("external_editor = {value}")).is_err(),
                "accepted invalid external editor: {value}"
            );
        }
    }

    #[test]
    fn auto_title_accepts_literal_string() {
        let settings: Settings = toml::from_str(r#"auto_title = "Daily Note""#).unwrap();

        assert_eq!(
            settings.auto_title,
            Some(AutoTitle::Literal(String::from("Daily Note")))
        );
    }

    #[test]
    fn auto_title_accepts_computed_struct() {
        let settings: Settings = toml::from_str(
            r#"
[auto_title]
kind = "date"
"#,
        )
        .unwrap();

        assert_eq!(
            settings.auto_title,
            Some(AutoTitle::Computed {
                kind: ComputedKind::Date,
            })
        );
    }

    #[test]
    fn auto_title_defaults_to_none() {
        let settings: Settings = toml::from_str("").unwrap();

        assert_eq!(settings.auto_title, None);
        assert_eq!(settings.custom_title, None);
    }

    #[test]
    fn remembered_custom_title_round_trips_without_changing_auto_title() {
        for mode in [
            "",
            "auto_title = 'Active title'\n",
            "auto_title = { kind = 'date' }\n",
        ] {
            let text = format!("{mode}custom_title = 'Daily journal 界'\n");
            let mut settings: Settings = toml::from_str(&text).unwrap();
            let original_mode = settings.auto_title.clone();
            settings.complete_missing_options().unwrap();
            let restored: Settings = toml::from_str(&settings.get_as_text().unwrap()).unwrap();
            assert_eq!(restored.auto_title, original_mode);
            assert_eq!(restored.custom_title.as_deref(), Some("Daily journal 界"));
        }
    }

    #[test]
    fn editor_word_wrap_defaults_on_and_can_be_disabled() {
        assert!(Settings::default().editor_word_wrap);
        assert!(toml::from_str::<Settings>("").unwrap().editor_word_wrap);
        let settings: Settings = toml::from_str("editor_word_wrap = false").unwrap();
        assert!(!settings.editor_word_wrap);
    }

    #[test]
    fn entry_priority_field_defaults_hidden_and_preserves_explicit_preferences() {
        assert!(!Settings::default().show_entry_priority);
        assert!(!toml::from_str::<Settings>("").unwrap().show_entry_priority);
        for enabled in [false, true] {
            let mut settings: Settings =
                toml::from_str(&format!("show_entry_priority = {enabled}")).unwrap();
            settings.complete_missing_options().unwrap();
            assert_eq!(settings.show_entry_priority, enabled);
            let serialized = settings.get_as_text().unwrap();
            assert_eq!(
                toml::from_str::<Settings>(&serialized)
                    .unwrap()
                    .show_entry_priority,
                enabled
            );
        }
    }

    #[test]
    fn entry_time_defaults_visible_in_24_hour_format_for_missing_settings() {
        for settings in [Settings::default(), toml::from_str::<Settings>("").unwrap()] {
            assert!(settings.show_entry_time);
            assert_eq!(settings.entry_time_format, EntryTimeFormat::TwentyFourHour);
        }
    }

    #[test]
    fn date_format_defaults_to_existing_appearance_when_missing() {
        for settings in [Settings::default(), toml::from_str::<Settings>("").unwrap()] {
            assert_eq!(settings.date_format, DateFormat::Default);
        }
    }

    #[test]
    fn date_format_preferences_round_trip_without_changing_title_or_time_settings() {
        for name in DateFormat::CHOICES {
            let mut settings: Settings = toml::from_str(&format!(
                "date_format = '{name}'\nshow_entry_time = false\nentry_time_format = '12h'\nauto_title = 'Daily'\n"
            ))
            .unwrap();
            let title = settings.auto_title.clone();
            let expected = settings.date_format;
            let reloaded: Settings = toml::from_str(&settings.get_as_text().unwrap()).unwrap();
            assert_eq!(reloaded.date_format, expected);
            assert!(!reloaded.show_entry_time);
            assert_eq!(reloaded.entry_time_format, EntryTimeFormat::TwelveHour);
            assert_eq!(reloaded.auto_title, title);
        }
    }

    #[test]
    fn date_format_preferences_reject_unsupported_patterns_and_types() {
        for value in [
            "'%Y%m%d'",
            "'%d-%m-%Y %H:%M'",
            "'locale'",
            "''",
            "24",
            "true",
            "[]",
        ] {
            assert!(toml::from_str::<Settings>(&format!("date_format = {value}")).is_err());
        }
    }

    #[test]
    fn entry_time_preferences_round_trip_without_changing_entry_defaults() {
        for (format, expected) in [
            ("24h", EntryTimeFormat::TwentyFourHour),
            ("12h", EntryTimeFormat::TwelveHour),
        ] {
            let mut settings: Settings = toml::from_str(&format!(
                "show_entry_time = false\nentry_time_format = '{format}'\nauto_title = 'Daily'\n"
            ))
            .unwrap();
            let title = settings.auto_title.clone();
            let reloaded: Settings = toml::from_str(&settings.get_as_text().unwrap()).unwrap();
            assert!(!reloaded.show_entry_time);
            assert_eq!(reloaded.entry_time_format, expected);
            assert_eq!(reloaded.auto_title, title);
        }
    }

    #[test]
    fn entry_time_preferences_reject_invalid_values() {
        for value in ["'am/pm'", "'24'", "24", "true", "[]"] {
            assert!(toml::from_str::<Settings>(&format!("entry_time_format = {value}")).is_err());
        }
        assert!(toml::from_str::<Settings>("show_entry_time = 'false'").is_err());
    }

    #[test]
    fn complete_missing_preserves_values() {
        let app_state_dir = PathBuf::from("/tmp/app-state");
        #[cfg(feature = "json")]
        let json_path = PathBuf::from("/tmp/entries.json");
        #[cfg(feature = "sqlite")]
        let sqlite_path = PathBuf::from("/tmp/entries.db");
        #[cfg(feature = "vjournal")]
        let vjournal_dir = PathBuf::from("/tmp/journal");
        let mut settings = Settings {
            backend_type: Some(BackendType::Json),
            scroll_per_page: Some(9),
            app_state_dir: Some(app_state_dir.clone()),
            #[cfg(feature = "json")]
            json_backend: JsonBackend {
                file_path: Some(json_path.clone()),
            },
            #[cfg(feature = "sqlite")]
            sqlite_backend: SqliteBackend {
                file_path: Some(sqlite_path.clone()),
            },
            #[cfg(feature = "vjournal")]
            vjournal_backend: VjournalBackend {
                directory: Some(vjournal_dir.clone()),
            },
            ..Default::default()
        };

        settings.complete_missing_options().unwrap();

        assert_eq!(settings.backend_type, Some(BackendType::Json));
        assert_eq!(settings.scroll_per_page, Some(9));
        assert_eq!(settings.app_state_dir, Some(app_state_dir));
        #[cfg(feature = "json")]
        assert_eq!(settings.json_backend.file_path, Some(json_path));
        #[cfg(feature = "sqlite")]
        assert_eq!(settings.sqlite_backend.file_path, Some(sqlite_path));
        #[cfg(feature = "vjournal")]
        assert_eq!(settings.vjournal_backend.directory, Some(vjournal_dir));
    }

    #[test]
    fn get_scroll_falls_back() {
        assert_eq!(Settings::default().get_scroll_per_page(), 5);
    }

    #[test]
    fn default_backend_preserves_existing_precedence() {
        let expected = if cfg!(feature = "sqlite") {
            BackendType::Sqlite
        } else if cfg!(feature = "json") {
            BackendType::Json
        } else if cfg!(feature = "vjournal") {
            BackendType::Vjournal
        } else {
            BackendType::File
        };
        let mut settings = Settings::default();
        settings.complete_missing_options().unwrap();
        assert_eq!(settings.backend_type, Some(expected));
    }

    #[test]
    fn get_as_text_completes_missing() {
        let mut settings = Settings::default();

        let text = settings.get_as_text().unwrap();

        assert!(text.contains("scroll_per_page = 5"));
        assert!(text.contains("history_limit = 10"));
        assert!(text.contains("colored_tags = true"));
        assert!(text.contains("editor_word_wrap = true"));
    }
}
