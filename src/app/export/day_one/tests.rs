use std::{fs, io::Read, path::Path};

use backend::datetime::{TimeZone, Utc};
use backend::{EntriesDTO, EntryDraft, JournalPrompt, Mood, protection::SecretString};
use serde_json::{Value, json};

use super::*;
use crate::{
    app::{
        filter::{Filter, FilterCriterion},
        test::create_default_app,
    },
    settings::{BackendType, ConfigContext},
};

const PASSWORD: &str = "day-one-export-test-password";
const PRIVATE_BODY: &str = "PRIVATE_EXPORT_BODY 世界\nSecond line";

fn isolate_paths<D: DataProvider>(app: &mut App<D>, root: &Path) {
    #[cfg(feature = "json")]
    {
        app.settings.json_backend.file_path = Some(root.join("source.json"));
    }
    #[cfg(feature = "sqlite")]
    {
        app.settings.sqlite_backend.file_path = Some(root.join("source.db"));
    }
    #[cfg(feature = "file")]
    {
        app.settings.file_backend.directory = Some(root.join("source-files"));
    }
    #[cfg(feature = "vjournal")]
    {
        app.settings.vjournal_backend.directory = Some(root.join("source-calendar"));
    }
    app.settings.app_state_dir = Some(root.join("state"));
    app.config_context = Some(ConfigContext {
        journal_name: Some("Export test".into()),
        return_to_journals: false,
        storage_overridden: false,
        settings_path: root.join("config.toml"),
        themes_path: root.join("themes"),
        active_theme_id: None,
        theme_warning: None,
        launch_details: vec![],
    });
}

fn example_entry() -> Entry {
    Entry::new(
        7,
        Utc.with_ymd_and_hms(2026, 11, 29, 22, 9, 31).unwrap(),
        "A title".into(),
        "Body".into(),
        vec!["Tag".into()],
        None,
    )
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

async fn protected_app(root: &Path) -> App<impl DataProvider> {
    let mut app = create_default_app();
    isolate_paths(&mut app, root);
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(0);
    app.protect_note(
        0,
        SecretString::from(PASSWORD.to_owned()),
        PRIVATE_BODY.into(),
    )
    .await
    .unwrap();
    app
}

#[test]
fn day_one_fields_preserve_unicode_markdown_and_explicit_utc_dates() {
    let mut entry = example_entry();
    entry.title = "雪 [walk] *bright* <home> #1 &copy; &#35; ~~strike~~\nnext\\path".into();
    entry.content = "Paragraph **bold**\r\n\n- α\n- 🙂\nTrailing spaces  \n".into();
    entry.tags = vec!["家族".into(), "a,b".into(), "mood:average".into()];
    entry.priority = Some(3);
    entry.mood = Some(Mood::Average);
    let converted = DayOneEntry::from_entry(&entry).unwrap();
    let value = serde_json::to_value(&converted).unwrap();
    assert_eq!(value["creationDate"], "2026-11-29T22:09:31Z");
    assert_eq!(value["modifiedDate"], value["creationDate"]);
    assert_eq!(value["timeZone"], "UTC");
    assert_eq!(
        value["text"],
        format!(
            "# 雪 \\[walk\\] \\*bright\\* \\<home\\> \\#1 \\&copy; \\&\\#35; \\~\\~strike\\~\\~ next\\\\path\n\n{}",
            entry.content
        )
    );
    assert_eq!(
        value["tags"],
        json!(["家族", "a,b", "mood:average", "MynaJournal priority: 3"])
    );
    assert_eq!(value["starred"], false);
    assert_eq!(value["isPinned"], false);
    assert_eq!(value["isAllDay"], false);
    assert_eq!(value["duration"], 0);
    assert!(value.get("richText").is_none());
    assert!(value.get("title").is_none());
    assert!(value.get("protection").is_none());
    assert!(value.get("creationDevice").is_none());
    let uuid = value["uuid"].as_str().unwrap();
    assert_eq!(uuid.len(), 32);
    assert!(
        uuid.bytes()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
    );
    assert_eq!(&uuid[12..13], "4");
    assert!(matches!(&uuid[16..17], "8" | "9" | "A" | "B"));
    assert_ne!(
        converted.uuid,
        DayOneEntry::from_entry(&entry).unwrap().uuid
    );
}

#[test]
fn empty_titles_do_not_add_headings_and_prompts_precede_the_body() {
    let mut entry = example_entry();
    entry.title.clear();
    entry.journal_prompt = Some(JournalPrompt {
        id: "prompt-test".into(),
        mood: Mood::Low,
        topic: "Reflection".into(),
        text: "What helped?\n\nAnything else? 🌿".into(),
    });
    assert_eq!(
        DayOneEntry::from_entry(&entry).unwrap().text,
        "Journal prompt:\n\n> What helped?\n> \n> Anything else? 🌿\n\n---\n\nBody"
    );
    entry.journal_prompt = None;
    entry.content.clear();
    assert!(DayOneEntry::from_entry(&entry).unwrap().text.is_empty());
}

#[test]
fn all_moods_use_lowercase_export_tags_without_changing_source_entries() {
    for (mood, expected) in [
        (Mood::Low, "mood:low"),
        (Mood::Average, "mood:average"),
        (Mood::High, "mood:high"),
    ] {
        let mut entry = example_entry();
        entry.mood = Some(mood);
        entry.tags = vec!["Original tag".into(), "MynaJournal mood: Average".into()];
        let original = entry.clone();
        let converted = DayOneEntry::from_entry(&entry).unwrap();
        assert_eq!(
            converted.tags,
            ["Original tag", "MynaJournal mood: Average", expected]
        );
        assert_eq!(entry, original);
    }
}

#[test]
fn generated_prompt_and_mood_tags_are_not_duplicated_or_inferred_from_prompt_mood() {
    let mut entry = example_entry();
    entry.tags = vec!["Original tag".into(), "prompt".into(), "mood:low".into()];
    entry.mood = Some(Mood::Low);
    entry.journal_prompt = Some(JournalPrompt {
        id: "saved-prompt".into(),
        mood: Mood::High,
        topic: "Reflection".into(),
        text: "A prompt chosen before the mood changed".into(),
    });
    let original = entry.clone();
    assert_eq!(DayOneEntry::from_entry(&entry).unwrap().tags, entry.tags);
    assert_eq!(entry, original);

    entry.tags = vec!["Original tag".into()];
    entry.mood = None;
    assert_eq!(
        DayOneEntry::from_entry(&entry).unwrap().tags,
        ["Original tag", "prompt"]
    );
    entry.journal_prompt = None;
    assert_eq!(
        DayOneEntry::from_entry(&entry).unwrap().tags,
        ["Original tag"]
    );
}

#[test]
fn prompts_follow_the_title_and_precede_unchanged_body_without_a_trailing_empty_separator() {
    let mut entry = example_entry();
    entry.content = "First paragraph 🙂\n\n## Body heading\nLast paragraph\n".into();
    entry.journal_prompt = Some(JournalPrompt {
        id: "prompt-test".into(),
        mood: Mood::Average,
        topic: "Reflection".into(),
        text: "What happened?\nWhat helped? 🌿".into(),
    });
    let original = entry.clone();
    let converted = DayOneEntry::from_entry(&entry).unwrap();
    assert_eq!(
        converted.text,
        format!(
            "# A title\n\nJournal prompt:\n\n> What happened?\n> What helped? 🌿\n\n---\n\n{}",
            entry.content
        )
    );
    assert_eq!(converted.tags, ["Tag", "prompt"]);
    assert_eq!(entry, original);

    entry.content.clear();
    assert_eq!(
        DayOneEntry::from_entry(&entry).unwrap().text,
        "# A title\n\nJournal prompt:\n\n> What happened?\n> What helped? 🌿"
    );
}

#[test]
fn dates_outside_import_range_and_leap_seconds_are_rejected() {
    let mut entry = example_entry();
    for year in [0, 10000] {
        entry.date = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).unwrap();
        assert!(DayOneEntry::from_entry(&entry).is_err());
    }
    entry.date = Utc
        .with_ymd_and_hms(2016, 12, 31, 23, 59, 59)
        .unwrap()
        .with_nanosecond(1_000_000_000)
        .unwrap();
    assert!(DayOneEntry::from_entry(&entry).is_err());
    for year in [1, 9999] {
        entry.date = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).unwrap();
        assert!(DayOneEntry::from_entry(&entry).is_ok());
    }
}

#[tokio::test]
async fn json_selection_includes_filtered_entries_and_single_export_ignores_selection() {
    let root = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    isolate_paths(&mut app, root.path());
    app.load_entries().await.unwrap();
    app.selected_entries.extend([0, 1]);
    app.apply_filter(Some(Filter {
        criteria: vec![FilterCriterion::Title("Title 2".into())],
        ..Filter::default()
    }));
    assert!(app.filtered_out_entries.contains(&0));
    let path = root.path().join("selected.json");
    app.export_day_one(path.clone().into(), None, false)
        .unwrap();
    let output = read_json(&path);
    assert_eq!(output["metadata"], json!({"version": "1.0"}));
    assert_eq!(output["entries"].as_array().unwrap().len(), 2);
    assert_eq!(output["entries"][0]["text"], "# Title 1\n\nContent 1");
    assert_eq!(output["entries"][1]["text"], "# Title 2\n\nContent 2");
    let single = root.path().join("single.json");
    app.export_day_one(single.clone().into(), Some(1), false)
        .unwrap();
    let output = read_json(&single);
    assert_eq!(output["entries"].as_array().unwrap().len(), 1);
    assert_eq!(output["entries"][0]["text"], "# Title 2\n\nContent 2");
}

#[tokio::test]
async fn zip_contains_only_a_readable_private_journal_json() {
    let root = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    isolate_paths(&mut app, root.path());
    app.load_entries().await.unwrap();
    let path = root.path().join("export/private/day-one.zip");
    app.export_day_one(path.clone().into(), Some(0), true)
        .unwrap();
    let mut archive = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    assert_eq!(archive.len(), 1);
    let mut member = archive.by_index(0).unwrap();
    assert_eq!(member.name().unwrap(), "Journal.json");
    assert_eq!(member.unix_mode().unwrap() & 0o777, 0o600);
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["entries"][0]["text"], "# Title 1\n\nContent 1");
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(path.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
}

#[tokio::test]
async fn empty_missing_or_invalid_selected_entries_preserve_existing_destination() {
    let root = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    isolate_paths(&mut app, root.path());
    app.load_entries().await.unwrap();
    for zipped in [false, true] {
        let path = root.path().join("existing");
        fs::write(&path, "Previous export").unwrap();
        app.selected_entries.clear();
        assert!(
            app.export_day_one(ExportTarget::inspect(path.clone()).unwrap(), None, zipped)
                .is_err()
        );
        assert!(
            app.export_day_one(
                ExportTarget::inspect(path.clone()).unwrap(),
                Some(999),
                zipped
            )
            .is_err()
        );
        app.selected_entries.extend([0, 999]);
        assert!(
            app.export_day_one(ExportTarget::inspect(path.clone()).unwrap(), None, zipped)
                .is_err()
        );
        app.selected_entries.clear();
        app.selected_entries.extend([0, 1]);
        app.entries.iter_mut().find(|e| e.id == 1).unwrap().date =
            Utc.with_ymd_and_hms(10000, 1, 1, 0, 0, 0).unwrap();
        assert!(
            app.export_day_one(ExportTarget::inspect(path.clone()).unwrap(), None, zipped)
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "Previous export");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}

#[tokio::test]
async fn locked_selections_fail_before_creating_or_replacing_an_export() {
    let root = tempfile::tempdir().unwrap();
    let mut app = protected_app(root.path()).await;
    app.selected_entries.extend([0, 1]);
    for zipped in [false, true] {
        let new = root.path().join("new/should-not-exist");
        let error = app
            .export_day_one(new.clone().into(), None, zipped)
            .unwrap_err();
        assert!(error.to_string().contains("Unlock every selected entry"));
        assert!(!new.parent().unwrap().exists());
        let existing = root.path().join("existing");
        fs::write(&existing, "Keep existing").unwrap();
        assert!(
            app.export_day_one(
                ExportTarget::inspect(existing.clone()).unwrap(),
                None,
                zipped
            )
            .is_err()
        );
        assert_eq!(fs::read_to_string(&existing).unwrap(), "Keep existing");
    }
}

#[tokio::test]
async fn unlocked_export_uses_private_session_without_changing_native_encrypted_export() {
    let root = tempfile::tempdir().unwrap();
    let mut app = protected_app(root.path()).await;
    let original = app
        .entries
        .iter()
        .find(|entry| entry.id == 0)
        .unwrap()
        .clone();
    app.unlock_note(0, SecretString::from(PASSWORD.to_owned()))
        .await
        .unwrap();
    app.selected_entries.extend([0, 1]);
    let path = root.path().join("day-one.json");
    app.export_day_one(path.clone().into(), None, false)
        .unwrap();
    let output = read_json(&path);
    assert_eq!(
        output["entries"][0]["text"],
        format!("# Title 1\n\n{PRIVATE_BODY}")
    );
    assert_eq!(output["entries"][0]["tags"], json!(["Tag 1", "Tag 2"]));
    assert!(output["entries"][0].get("protection").is_none());
    assert!(
        !fs::read_to_string(path)
            .unwrap()
            .contains("AGE ENCRYPTED FILE")
    );
    assert_eq!(
        app.entries.iter().find(|entry| entry.id == 0),
        Some(&original)
    );
    let native = root.path().join("native.json");
    app.export_entries(native.clone()).await.unwrap();
    let contents = fs::read_to_string(native).unwrap();
    assert!(!contents.contains("PRIVATE_EXPORT_BODY"));
    let dto: EntriesDTO = serde_json::from_str(&contents).unwrap();
    assert_eq!(
        dto.entries
            .iter()
            .find(|entry| entry.protection.is_some())
            .unwrap()
            .protection,
        original.protection
    );
}

#[tokio::test]
async fn relocking_or_changing_a_protected_entry_invalidates_export_after_destination_selection() {
    let root = tempfile::tempdir().unwrap();
    let mut app = protected_app(root.path()).await;
    app.unlock_note(0, SecretString::from(PASSWORD.to_owned()))
        .await
        .unwrap();
    let path = root.path().join("private.json");
    let target = ExportTarget::inspect(path.clone()).unwrap();
    app.lock_note(0);
    assert!(app.export_day_one(target, Some(0), false).is_err());
    assert!(!path.exists());
    app.unlock_note(0, SecretString::from(PASSWORD.to_owned()))
        .await
        .unwrap();
    app.security.sessions.get_mut(&0).unwrap().entry.protection = None;
    assert!(
        app.export_day_one(path.clone().into(), Some(0), false)
            .is_err()
    );
    assert!(!path.exists());
}

#[tokio::test]
async fn export_reuses_destination_guards_and_requires_confirmed_replacement() {
    let root = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    isolate_paths(&mut app, root.path());
    app.load_entries().await.unwrap();
    for name in [
        "config.toml",
        "themes/custom.toml",
        "state/state.json",
        "source.json.myna-lock.json",
    ] {
        let path = root.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "Original settings or protection").unwrap();
        assert!(
            app.export_day_one(ExportTarget::inspect(path.clone()).unwrap(), Some(0), false)
                .is_err()
        );
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "Original settings or protection"
        );
    }
    let path = root.path().join("output.json");
    fs::write(&path, "Previous export").unwrap();
    assert!(
        app.export_day_one(path.clone().into(), Some(0), false)
            .is_err()
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "Previous export");
    app.export_day_one(ExportTarget::inspect(path.clone()).unwrap(), Some(0), false)
        .unwrap();
    assert_eq!(
        read_json(&path)["entries"][0]["text"],
        "# Title 1\n\nContent 1"
    );
}

#[tokio::test]
async fn all_backends_export_loaded_entries_before_and_after_whole_journal_protection() {
    use backend::journal::{JournalBackend, JournalProvider};
    let root = tempfile::tempdir().unwrap();
    let backends = vec![
        #[cfg(feature = "json")]
        (
            BackendType::Json,
            JournalBackend::Json(root.path().join("json/source.json")),
        ),
        #[cfg(feature = "sqlite")]
        (
            BackendType::Sqlite,
            JournalBackend::Sqlite(root.path().join("sqlite/source.db")),
        ),
        #[cfg(feature = "file")]
        (
            BackendType::File,
            JournalBackend::File(
                root.path().join("file/source-files"),
                backend::FileFormat::Plain,
            ),
        ),
        #[cfg(feature = "vjournal")]
        (
            BackendType::Vjournal,
            JournalBackend::Vjournal(root.path().join("vjournal/source-calendar")),
        ),
    ];
    for (kind, backend) in backends {
        let profile = backend.path().parent().unwrap().to_owned();
        fs::create_dir_all(&profile).unwrap();
        let provider = JournalProvider::open(backend).await.unwrap();
        let mut app = App::new(provider, crate::settings::Settings::default());
        isolate_paths(&mut app, &profile);
        app.settings.backend_type = Some(kind);
        app.data_provide
            .add_entry(
                EntryDraft::new(
                    example_entry().date,
                    "Shared title".into(),
                    vec!["Shared tag".into()],
                    Some(3),
                )
                .with_content(PRIVATE_BODY.into()),
            )
            .await
            .unwrap();
        app.load_entries().await.unwrap();
        let id = app.entries[0].id;
        let saved_date = app.entries[0].date;
        app.current_entry_id = Some(id);
        app.selected_entries.insert(id);
        for protected in [false, true] {
            if protected {
                app.enable_journal_protection(PASSWORD.to_owned().into())
                    .await
                    .unwrap();
                assert!(app.journal_is_protected());
                app.selected_entries.insert(app.current_entry_id.unwrap());
            }
            let path = profile.join(format!("export-{protected}.json"));
            app.export_day_one(path.clone().into(), None, false)
                .unwrap();
            let output = read_json(&path);
            assert_eq!(output["entries"].as_array().unwrap().len(), 1);
            assert_eq!(
                output["entries"][0]["text"],
                format!("# Shared title\n\n{PRIVATE_BODY}")
            );
            assert_eq!(
                output["entries"][0]["tags"],
                json!(["Shared tag", "MynaJournal priority: 3"])
            );
            let exported_date = backend::datetime::DateTime::parse_from_rfc3339(
                output["entries"][0]["creationDate"].as_str().unwrap(),
            )
            .unwrap();
            assert_eq!(exported_date.with_timezone(&Utc), saved_date);
        }
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn whole_journal_export_does_not_refresh_write_baseline_behind_editor() {
    use backend::journal::{JournalBackend, JournalProvider};
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source.json");
    let provider = JournalProvider::open(JournalBackend::Json(source.clone()))
        .await
        .unwrap();
    let mut app = App::new(provider, crate::settings::Settings::default());
    isolate_paths(&mut app, root.path());
    app.settings.backend_type = Some(BackendType::Json);
    app.data_provide
        .add_entry(
            EntryDraft::new(example_entry().date, "Title".into(), vec![], None)
                .with_content("Earlier saved body".into()),
        )
        .await
        .unwrap();
    app.load_entries().await.unwrap();
    app.enable_journal_protection(PASSWORD.to_owned().into())
        .await
        .unwrap();
    let previous = fs::read(&source).unwrap();
    app.update_current_entry_content("Displayed saved body".into())
        .await
        .unwrap();
    fs::write(&source, previous).unwrap();
    let path = root.path().join("export.json");
    app.export_day_one(path.clone().into(), app.current_entry_id, false)
        .unwrap();
    assert_eq!(
        read_json(&path)["entries"][0]["text"],
        "# Title\n\nDisplayed saved body"
    );
    assert!(
        app.update_current_entry_content("Must not overwrite externally changed data".into())
            .await
            .is_err()
    );
}
