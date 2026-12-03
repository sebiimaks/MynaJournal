use super::*;
use crate::app::test::create_default_app;

fn key(code: KeyCode) -> Input {
    Input::new(code, KeyModifiers::NONE)
}

#[tokio::test]
async fn suggested_names_cannot_escape_existing_directories_and_remain_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let dotted = dir.path().join("exports.v1");
    std::fs::create_dir(&dotted).unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(dotted.clone());
    let mut entry = app.entries[0].clone();
    for title in [
        "../victim".to_owned(),
        "/tmp/victim".to_owned(),
        "a\\b\n\0:c".to_owned(),
        String::new(),
        "🦀".repeat(500),
    ] {
        entry.title = title;
        let mut popup = ExportPopup::create_entry_content(&entry, &app).unwrap();
        let PopupReturn::Apply((target, _, _)) = popup.handle_input(&key(KeyCode::Enter)) else {
            panic!("new export should be accepted");
        };
        assert_eq!(
            target.path().parent().unwrap(),
            std::fs::canonicalize(&dotted).unwrap()
        );
        assert!(target.path().file_name().unwrap().len() < 200);
    }
}

#[tokio::test]
async fn existing_files_require_explicit_replacement_and_keep_the_original_on_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing-no-extension");
    std::fs::write(&path, "keep").unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(path.clone());
    let mut popup = ExportPopup::create_entry_content(&app.entries[0], &app).unwrap();
    assert!(matches!(
        popup.handle_input(&key(KeyCode::Enter)),
        PopupReturn::KeepPopup
    ));
    assert!(popup.replacement.is_some());
    assert!(matches!(
        popup.handle_input(&key(KeyCode::Enter)),
        PopupReturn::KeepPopup
    ));
    assert!(matches!(
        popup.handle_input(&key(KeyCode::Char('n'))),
        PopupReturn::KeepPopup
    ));
    assert!(popup.replacement.is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "keep");
    assert!(matches!(
        popup.handle_input(&key(KeyCode::Enter)),
        PopupReturn::KeepPopup
    ));
    let PopupReturn::Apply((target, _, _)) = popup.handle_input(&key(KeyCode::Char('y'))) else {
        panic!("explicit replacement should be accepted");
    };
    assert_eq!(target.path(), std::fs::canonicalize(path).unwrap());
    assert!(target.replaces_file());
}

#[tokio::test]
async fn changing_format_updates_only_generated_paths_and_restores_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(dir.path().to_path_buf());
    for single in [false, true] {
        let mut popup = if single {
            ExportPopup::create_entry_content(&app.entries[0], &app).unwrap()
        } else {
            ExportPopup::create_multi_select(&app).unwrap()
        };
        let original = PathBuf::from(&popup.path_txt.lines()[0]);
        popup.handle_input(&key(KeyCode::Left));
        popup.handle_input(&key(KeyCode::Tab));
        assert_eq!(popup.format, ExportFormat::DayOneZip);
        let zip = PathBuf::from(&popup.path_txt.lines()[0]);
        assert_eq!(zip.parent(), original.parent());
        assert_eq!(zip.extension().unwrap(), "zip");
        assert!(
            zip.file_stem()
                .unwrap()
                .to_string_lossy()
                .ends_with("_day_one")
        );
        popup.handle_input(&key(KeyCode::Tab));
        assert_eq!(popup.format, ExportFormat::DayOneJson);
        let json = PathBuf::from(&popup.path_txt.lines()[0]);
        assert_eq!(json, zip.with_extension("json"));
        assert_ne!(json, original);
        popup.handle_input(&key(KeyCode::Tab));
        assert_eq!(popup.format, ExportFormat::Default);
        assert_eq!(PathBuf::from(&popup.path_txt.lines()[0]), original);
        popup.handle_input(&key(KeyCode::BackTab));
        assert_eq!(popup.format, ExportFormat::DayOneJson);
        popup.handle_input(&key(KeyCode::Char('x')));
        let edited = popup.path_txt.lines()[0].clone();
        popup.handle_input(&key(KeyCode::Tab));
        assert_eq!(popup.path_txt.lines()[0], edited);
    }
    let explicit = dir.path().join("chosen.json");
    app.settings.export.default_path = Some(explicit.clone());
    let mut popup = ExportPopup::create_multi_select(&app).unwrap();
    popup.handle_input(&key(KeyCode::Tab));
    assert_eq!(PathBuf::from(&popup.path_txt.lines()[0]), explicit);
    assert_eq!(popup.path_err_msg, "Use a .zip filename");
}

#[tokio::test]
async fn day_one_formats_reject_mismatched_extensions_before_confirmation_and_accept_corrections() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.selected_entries.insert(0);
    app.protect_note(
        0,
        "Export test password".to_owned().into(),
        "Private body".into(),
    )
    .await
    .unwrap();

    for (tabs, extension) in [(1, "ZIP"), (2, "JSON")] {
        for filename in [
            "existing.txt",
            "existing",
            "existing.zip.json",
            "existing.json.zip",
        ] {
            if filename.ends_with(&format!(".{}", extension.to_ascii_lowercase())) {
                continue;
            }
            let original = dir.path().join(filename);
            std::fs::write(&original, "Keep this file").unwrap();
            app.settings.export.default_path = Some(original.clone());
            let mut popup = ExportPopup::create_multi_select(&app).unwrap();
            for _ in 0..tabs {
                popup.handle_input(&key(KeyCode::Tab));
            }
            assert_eq!(PathBuf::from(&popup.path_txt.lines()[0]), original);
            assert!(matches!(
                popup.handle_input(&key(KeyCode::Enter)),
                PopupReturn::KeepPopup
            ));
            assert_eq!(
                popup.path_err_msg,
                format!("Use a .{} filename", extension.to_ascii_lowercase())
            );
            assert!(popup.replacement.is_none());
            assert!(popup.plaintext_confirmation.is_none());
            assert_eq!(
                std::fs::read_to_string(&original).unwrap(),
                "Keep this file"
            );

            let corrected = original.with_extension(extension);
            popup.path_txt = TextArea::new(vec![corrected.to_string_lossy().into_owned()]);
            assert!(matches!(
                popup.handle_input(&key(KeyCode::Enter)),
                PopupReturn::KeepPopup
            ));
            assert!(popup.path_err_msg.is_empty());
            assert!(popup.replacement.is_none());
            assert!(popup.plaintext_confirmation.is_some());
            let PopupReturn::Apply((target, _, _)) = popup.handle_input(&key(KeyCode::Char('y')))
            else {
                panic!("a corrected extension should allow explicit plaintext consent");
            };
            assert_eq!(
                target.path(),
                std::fs::canonicalize(dir.path())
                    .unwrap()
                    .join(corrected.file_name().unwrap())
            );
        }
    }
}

#[tokio::test]
async fn day_one_protected_selection_requires_explicit_plaintext_consent() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(dir.path().to_path_buf());
    app.selected_entries.extend([0, 1]);
    app.protect_note(
        0,
        "Export test password".to_owned().into(),
        "Private body".into(),
    )
    .await
    .unwrap();
    let mut native = ExportPopup::create_multi_select(&app).unwrap();
    assert!(matches!(
        native.handle_input(&key(KeyCode::Enter)),
        PopupReturn::Apply((_, None, ExportFormat::Default))
    ));
    for tabs in [1, 2] {
        let mut popup = ExportPopup::create_multi_select(&app).unwrap();
        for _ in 0..tabs {
            popup.handle_input(&key(KeyCode::Tab));
        }
        let format = popup.format;
        let path = PathBuf::from(&popup.path_txt.lines()[0]);
        assert!(matches!(
            popup.handle_input(&key(KeyCode::Enter)),
            PopupReturn::KeepPopup
        ));
        assert!(popup.plaintext_confirmation.is_some());
        assert!(matches!(
            popup.handle_input(&key(KeyCode::Enter)),
            PopupReturn::KeepPopup
        ));
        popup.handle_input(&key(KeyCode::Tab));
        assert_eq!(popup.format, format);
        assert!(matches!(
            popup.handle_input(&key(KeyCode::Char('n'))),
            PopupReturn::KeepPopup
        ));
        assert!(popup.plaintext_confirmation.is_none());
        assert!(!path.exists());
        popup.handle_input(&key(KeyCode::Enter));
        assert!(matches!(
            popup.handle_input(&Input::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            PopupReturn::Cancel
        ));
        assert!(!path.exists());

        let mut popup = ExportPopup::create_multi_select(&app).unwrap();
        for _ in 0..tabs {
            popup.handle_input(&key(KeyCode::Tab));
        }
        popup.handle_input(&key(KeyCode::Enter));
        let PopupReturn::Apply((target, None, returned_format)) =
            popup.handle_input(&key(KeyCode::Char('y')))
        else {
            panic!("explicit plaintext consent should accept the export");
        };
        assert_eq!(returned_format, format);
        assert_eq!(
            target.path(),
            std::fs::canonicalize(dir.path())
                .unwrap()
                .join(path.file_name().unwrap())
        );
        assert!(!path.exists());
    }
}

#[tokio::test]
async fn replacement_consent_does_not_also_authorize_plaintext_export() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing.json");
    std::fs::write(&path, "keep this file").unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(path.clone());
    app.selected_entries.insert(0);
    app.protect_note(
        0,
        "Export test password".to_owned().into(),
        "Private body".into(),
    )
    .await
    .unwrap();
    let mut popup = ExportPopup::create_multi_select(&app).unwrap();
    popup.handle_input(&key(KeyCode::Tab));
    popup.handle_input(&key(KeyCode::Tab));
    popup.handle_input(&key(KeyCode::Enter));
    assert!(popup.replacement.is_some());
    assert!(popup.plaintext_confirmation.is_none());
    assert!(matches!(
        popup.handle_input(&key(KeyCode::Char('y'))),
        PopupReturn::KeepPopup
    ));
    assert!(popup.replacement.is_none());
    assert!(popup.plaintext_confirmation.is_some());
    popup.handle_input(&key(KeyCode::Esc));
    assert!(popup.plaintext_confirmation.is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "keep this file");
    popup.handle_input(&key(KeyCode::Enter));
    assert!(popup.replacement.is_some());
    popup.handle_input(&key(KeyCode::Char('y')));
    let PopupReturn::Apply((target, None, ExportFormat::DayOneJson)) =
        popup.handle_input(&key(KeyCode::Char('y')))
    else {
        panic!("both confirmations should accept the export");
    };
    assert!(target.replaces_file());
    assert_eq!(target.path(), std::fs::canonicalize(&path).unwrap());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "keep this file");
}

#[tokio::test]
async fn export_popup_renders_format_warning_and_highlighted_commands_within_small_screens() {
    use ratatui::{Terminal, backend::TestBackend};
    let dir = tempfile::tempdir().unwrap();
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(dir.path().to_path_buf());
    let mut popup = ExportPopup::create_multi_select(&app).unwrap();
    popup.handle_input(&key(KeyCode::Tab));
    for (width, height) in [
        (0, 0),
        (1, 1),
        (2, 2),
        (10, 5),
        (40, 20),
        (80, 24),
        (120, 30),
    ] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
            .unwrap();
        if width == 120 {
            let buffer = terminal.backend().buffer();
            let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
            assert!(text.contains("Format: Day One ZIP"));
            assert!(text.contains("Day One exports are not encrypted."));
            assert!(text.contains("Confirm: Enter, <Ctrl-m>"));
            let start =
                text[..text.find("Format: Tab").unwrap()].chars().count() + "Format: ".len();
            assert_eq!(buffer.content[start].fg, menu_key_style().fg.unwrap());
        }
    }
}

#[tokio::test]
async fn day_one_format_is_dispatched_from_single_and_selected_entry_popups() {
    use crate::app::{UIComponents, ui::commands::UICommand};
    let dir = tempfile::tempdir().unwrap();
    for single in [false, true] {
        for zipped in [false, true] {
            let mut app = create_default_app();
            app.load_entries().await.unwrap();
            let extension = if zipped { "zip" } else { "json" };
            let path = dir.path().join(format!("{single}-{zipped}.{extension}"));
            app.settings.export.default_path = Some(path.clone());
            app.settings.export.show_confirmation = false;
            let mut ui = UIComponents::new(Styles::default());
            ui.set_current_entry(Some(0), &mut app);
            let command = if single {
                UICommand::ExportEntryContent
            } else {
                ui.entries_list.multi_select_mode = true;
                app.selected_entries.extend([0, 1]);
                UICommand::MulSelExportEntries
            };
            command.execute(&mut ui, &mut app).await.unwrap();
            ui.handle_input(&key(KeyCode::Tab), &mut app).await.unwrap();
            if !zipped {
                ui.handle_input(&key(KeyCode::Tab), &mut app).await.unwrap();
            }
            ui.handle_input(
                &Input::new(KeyCode::Char('m'), KeyModifiers::CONTROL),
                &mut app,
            )
            .await
            .unwrap();
            assert!(!ui.has_popup());
            let bytes = std::fs::read(path).unwrap();
            if zipped {
                assert!(bytes.starts_with(b"PK\x03\x04"));
            } else {
                let output: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(
                    output["entries"].as_array().unwrap().len(),
                    if single { 1 } else { 2 }
                );
                assert!(
                    output["entries"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains("Content 1")
                );
            }
        }
    }
}

#[tokio::test]
async fn relocking_a_selected_note_before_plaintext_confirmation_prevents_any_export() {
    use crate::app::{
        UIComponents,
        ui::{Popup, commands::UICommand},
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("protected.json");
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.settings.export.default_path = Some(path.clone());
    let password = "Export test password";
    app.settings.security.lock_on_leave = false;
    app.protect_note(0, password.to_owned().into(), "Private body".into())
        .await
        .unwrap();
    app.unlock_note(0, password.to_owned().into())
        .await
        .unwrap();
    let mut ui = UIComponents::new(Styles::default());
    ui.set_current_entry(Some(1), &mut app);
    ui.entries_list.multi_select_mode = true;
    app.selected_entries.extend([0, 1]);
    UICommand::MulSelExportEntries
        .execute(&mut ui, &mut app)
        .await
        .unwrap();
    ui.handle_input(&key(KeyCode::Tab), &mut app).await.unwrap();
    ui.handle_input(&key(KeyCode::Tab), &mut app).await.unwrap();
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(
        matches!(ui.popup_stack.last(), Some(Popup::Export(popup)) if popup.plaintext_confirmation.is_some())
    );
    assert!(!app.is_locked(0));
    app.lock_note(0);
    ui.handle_input(&key(KeyCode::Char('y')), &mut app)
        .await
        .unwrap();
    assert!(matches!(ui.popup_stack.last(), Some(Popup::MsgBox(_))));
    assert!(!path.exists());
}
