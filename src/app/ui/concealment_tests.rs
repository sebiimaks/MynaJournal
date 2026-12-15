use backend::DataProvider;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

use super::*;
use crate::app::test::create_default_app;

fn key(code: KeyCode) -> Input {
    Input::new(code, KeyModifiers::NONE)
}

fn control(code: char) -> Input {
    Input::new(KeyCode::Char(code), KeyModifiers::CONTROL)
}

async fn journal_app(protected: bool) -> (App<impl DataProvider>, UIComponents<'static>) {
    let mut app = create_default_app();
    app.data_provide.journal_protected = protected;
    app.load_entries().await.unwrap();
    let mut ui = UIComponents::new(Styles::default());
    ui.set_current_entry(Some(0), &mut app);
    (app, ui)
}

fn render<D: DataProvider>(
    ui: &mut UIComponents<'_>,
    app: &App<D>,
    width: u16,
    height: u16,
) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| ui.render_ui(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

fn text(buffer: &Buffer) -> String {
    buffer.content.iter().map(|cell| cell.symbol()).collect()
}

#[tokio::test]
async fn concealment_preserves_drafts_modes_focus_selection_and_rendered_cursor() {
    for protected in [false, true] {
        for mode in [EditorMode::Normal, EditorMode::Insert, EditorMode::Visual] {
            let (mut app, mut ui) = journal_app(protected).await;
            ui.change_active_control(ControlType::EntryContentTxt);
            ui.editor
                .set_entry_content("Private unsaved draft\nKeep my cursor and selection", &app);
            ui.editor.set_editor_mode(mode);
            ui.handle_input(&key(KeyCode::Left), &mut app)
                .await
                .unwrap();
            app.selected_entries.insert(0);
            let before = render(&mut ui, &app, 100, 30);
            let content = ui.editor.get_content();
            ui.handle_input(&control('o'), &mut app).await.unwrap();
            assert!(ui.is_details_hidden());
            assert!(app.redraw_after_restore);
            app.redraw_after_restore = false;
            render(&mut ui, &app, 100, 30);
            assert_eq!(ui.editor.get_content(), content);
            assert!(ui.has_unsaved());
            assert!(!ui.take_lock_all_request());
            assert_eq!(app.current_entry_id, Some(0));
            assert!(app.selected_entries.contains(&0));
            ui.handle_input(&control('o'), &mut app).await.unwrap();
            assert!(!ui.is_details_hidden());
            assert!(app.redraw_after_restore);
            assert_eq!(render(&mut ui, &app, 100, 30), before, "mode={mode:?}");
        }
    }
}

#[tokio::test]
async fn hidden_screen_masks_entry_text_preserving_metadata_layout_and_popup_privacy() {
    for protected in [false, true] {
        use crate::settings::EntryTimeFormat;
        let (mut app, mut ui) = journal_app(protected).await;
        for entry in &mut app.entries {
            entry.title = "PRIVATE_TITLE_CANARY".into();
            entry.tags = vec!["PRIVATE_TAG_CANARY".into()];
        }
        ui.editor
            .set_entry_content("PRIVATE_CONTENT_CANARY. Next-word!", &app);
        for format in [EntryTimeFormat::TwentyFourHour, EntryTimeFormat::TwelveHour] {
            app.settings.entry_time_format = format;
            let visible = render(&mut ui, &app, 160, 30);
            ui.toggle_details_hidden(&mut app);
            let hidden = render(&mut ui, &app, 160, 30);
            let screen = text(&hidden);
            assert!(!screen.contains("PRIVATE"));
            for entry in &app.entries {
                let expected = entry
                    .date
                    .with_timezone(&backend::datetime::Local)
                    .format(match format {
                        EntryTimeFormat::TwentyFourHour => "%d.%m.%Y %H:%M",
                        EntryTimeFormat::TwelveHour => "%d.%m.%Y %I:%M %P",
                    })
                    .to_string();
                assert!(screen.contains(&expected));
            }
            assert_eq!(hidden, render(&mut ui, &app, 160, 30));
            for y in 1..28 {
                for x in 0..160 {
                    let a = &hidden[(x, y)];
                    let b = &visible[(x, y)];
                    assert_eq!(a.style(), b.style());
                    if !b.symbol().chars().any(text_mask::is_word_character) {
                        assert_eq!(a.symbol(), b.symbol());
                    }
                }
            }
            ui.toggle_details_hidden(&mut app);
        }
        ui.toggle_details_hidden(&mut app);
        ui.show_err_msg("PRIVATE_ERROR_CANARY with /private/path".into());
        for (width, height) in [(1, 1), (5, 3), (12, 4), (80, 24), (160, 50)] {
            let screen = text(&render(&mut ui, &app, width, height));
            assert!(!screen.contains("PRIVATE"));
            assert!(!screen.contains("/private/path"));
        }
    }
}

#[tokio::test]
async fn hidden_editor_types_q_saves_original_content_and_keeps_auto_title_setting() {
    for protected in [false, true] {
        let (mut app, mut ui) = journal_app(protected).await;
        app.settings = toml::from_str("auto_title = 'Daily journal'").unwrap();
        let original_title_setting = app.settings.auto_title.clone();
        let original_title = app.get_current_entry().unwrap().title.clone();
        ui.change_active_control(ControlType::EntryContentTxt);
        ui.editor.set_entry_content("", &app);
        ui.editor.set_editor_mode(EditorMode::Insert);
        ui.toggle_details_hidden(&mut app);
        for c in "quietly writing".chars() {
            assert_eq!(
                ui.handle_input(&key(KeyCode::Char(c)), &mut app)
                    .await
                    .unwrap(),
                HandleInputReturnType::Handled
            );
        }
        let screen = text(&render(&mut ui, &app, 120, 30));
        assert!(!screen.contains("quietly"));
        assert!(screen.contains("writing"));
        UICommand::SaveEntryContent
            .execute(&mut ui, &mut app)
            .await
            .unwrap();
        assert!(!text(&render(&mut ui, &app, 120, 30)).contains("writing"));
        assert_eq!(app.settings.auto_title, original_title_setting);
        assert_eq!(app.get_current_entry().unwrap().title, original_title);
        assert_eq!(app.get_current_entry().unwrap().content, "quietly writing");
        let saved = app.data_provide.load_all_entries().await.unwrap();
        assert_eq!(
            saved.iter().find(|e| e.id == 0).unwrap().content,
            "quietly writing"
        );
        assert!(!ui.has_unsaved());
    }
}

#[tokio::test]
async fn concealment_intercepts_popup_shortcuts_before_the_popup_and_restores_its_state() {
    for protected in [false, true] {
        for command in [
            UICommand::EditCurrentEntry,
            UICommand::ShowHelp,
            UICommand::ShowFilter,
            UICommand::ShowFuzzyFind,
            UICommand::ShowSortOptions,
        ] {
            let (mut app, mut ui) = journal_app(protected).await;
            command.execute(&mut ui, &mut app).await.unwrap();
            assert!(ui.has_popup());
            let before = render(&mut ui, &app, 120, 40);
            let count = ui.popup_stack.len();
            ui.handle_input(&control('o'), &mut app).await.unwrap();
            assert!(ui.is_details_hidden(), "{command:?}");
            for input in [
                key(KeyCode::Enter),
                key(KeyCode::Esc),
                key(KeyCode::Char('o')),
                key(KeyCode::Char('x')),
                key(KeyCode::Tab),
            ] {
                ui.handle_input(&input, &mut app).await.unwrap();
            }
            assert_eq!(ui.popup_stack.len(), count);
            ui.handle_input(&control('o'), &mut app).await.unwrap();
            assert_eq!(render(&mut ui, &app, 120, 40), before, "{command:?}");
        }
    }
}

#[tokio::test]
async fn concealment_covers_config_export_and_password_popups_without_consuming_input() {
    let (mut app, mut ui) = journal_app(true).await;
    let directory = tempfile::tempdir().unwrap();
    let mut config = ConfigPopup::new(
        crate::settings::document::ConfigDocument::load(directory.path().join("config.toml"))
            .unwrap(),
        themes::ThemeStore::from_directory(directory.path().join("themes")).unwrap(),
        &app.settings,
        &ui.styles,
        Some("tui"),
        30,
    )
    .unwrap();
    config.set_journal_protected(true);
    let export = ExportPopup::create_entry_content(app.get_current_entry().unwrap(), &app).unwrap();
    let password = journal_security_popup::JournalSecurityPopup::new(
        journal_security_popup::JournalPasswordAction::Change,
    );
    for popup in [
        Popup::Config(Box::new(config)),
        Popup::Export(Box::new(export)),
        Popup::JournalSecurity(Box::new(password)),
    ] {
        ui.popup_stack.push(popup);
        let before = render(&mut ui, &app, 120, 40);
        ui.handle_input(&control('o'), &mut app).await.unwrap();
        for input in [
            key(KeyCode::Enter),
            key(KeyCode::Char('x')),
            key(KeyCode::Esc),
        ] {
            ui.handle_input(&input, &mut app).await.unwrap();
        }
        assert!(ui.is_details_hidden());
        assert_eq!(ui.popup_stack.len(), 1);
        ui.handle_input(&control('o'), &mut app).await.unwrap();
        assert_eq!(render(&mut ui, &app, 120, 40), before);
        ui.popup_stack.pop();
    }
}

#[tokio::test]
async fn concealment_repaints_a_previously_visible_terminal_without_private_cells() {
    for protected in [false, true] {
        let (mut app, mut ui) = journal_app(protected).await;
        ui.editor.set_entry_content("VISIBLE_BODY_CANARY", &app);
        ui.show_err_msg("VISIBLE_POPUP_CANARY".into());
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|frame| ui.render_ui(frame, &app)).unwrap();
        assert!(text(terminal.backend().buffer()).contains("VISIBLE_POPUP_CANARY"));
        ui.handle_input(&control('o'), &mut app).await.unwrap();
        terminal.draw(|frame| ui.render_ui(frame, &app)).unwrap();
        let hidden = text(terminal.backend().buffer());
        assert!(!hidden.contains("CANARY"));
        assert!(hidden.contains("Show details"));
        assert!(ui.pane_split.is_none());
    }
}

#[tokio::test]
async fn multiselect_concealment_preserves_selection_and_disables_note_security() {
    let (mut app, mut ui) = journal_app(true).await;
    UICommand::EnterMultiSelectMode
        .execute(&mut ui, &mut app)
        .await
        .unwrap();
    app.selected_entries.insert(0);
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    render(&mut ui, &app, 120, 30);
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    assert!(ui.entries_list.multi_select_mode);
    assert!(app.selected_entries.contains(&0));
    for command in [
        UICommand::ShowSecurity,
        UICommand::LockNote,
        UICommand::LockAllNotes,
    ] {
        command.execute(&mut ui, &mut app).await.unwrap();
        assert!(!ui.has_popup());
        assert!(!ui.take_lock_all_request());
    }
    let screen = text(&render(&mut ui, &app, 120, 30));
    assert!(screen.contains("Hide details"));
    assert!(!screen.contains("Entry security"));
}

#[tokio::test]
async fn password_privacy_shield_cannot_be_revealed_by_ctrl_o() {
    for protected in [false, true] {
        let (mut app, mut ui) = journal_app(protected).await;
        ui.privacy_shield = true;
        ui.handle_input(&control('o'), &mut app).await.unwrap();
        assert!(ui.privacy_shield);
        assert!(!ui.is_details_hidden());
        assert!(!text(&render(&mut ui, &app, 100, 30)).contains("Content 1"));
    }
}

#[tokio::test]
async fn unprotected_journals_offer_hide_details_and_keep_note_security() {
    let (mut app, mut ui) = journal_app(false).await;
    let visible = text(&render(&mut ui, &app, 160, 30));
    assert!(visible.contains("Entry security: L"));
    assert!(visible.contains("Hide details: <Ctrl-o>"));
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    assert!(ui.is_details_hidden());
    let hidden = text(&render(&mut ui, &app, 160, 30));
    assert!(hidden.contains("Entry security: L"));
    assert!(hidden.contains("Show details: <Ctrl-o>"));
    assert!(!hidden.contains("Content 1"));
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    ui.handle_input(&key(KeyCode::Char('L')), &mut app)
        .await
        .unwrap();
    assert!(matches!(ui.popup_stack.last(), Some(Popup::Security(_))));
    let password_popup = render(&mut ui, &app, 160, 30);
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    assert!(text(&render(&mut ui, &app, 160, 30)).contains("Dialog hidden"));
    ui.handle_input(&key(KeyCode::Char('x')), &mut app)
        .await
        .unwrap();
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    assert_eq!(render(&mut ui, &app, 160, 30), password_popup);
}

#[tokio::test]
async fn q_leaves_multi_select_without_quitting_or_revealing_details() {
    for protected in [false, true] {
        for hidden in [false, true] {
            for selected in [false, true] {
                let (mut app, mut ui) = journal_app(protected).await;
                UICommand::EnterMultiSelectMode
                    .execute(&mut ui, &mut app)
                    .await
                    .unwrap();
                if selected {
                    app.selected_entries.insert(0);
                }
                if hidden {
                    ui.handle_input(&control('o'), &mut app).await.unwrap();
                }
                assert!(matches!(
                    ui.handle_input(&key(KeyCode::Char('q')), &mut app)
                        .await
                        .unwrap(),
                    HandleInputReturnType::Handled
                ));
                assert!(!ui.entries_list.multi_select_mode);
                assert!(app.selected_entries.is_empty());
                assert_eq!(ui.is_details_hidden(), hidden);
            }
        }
    }
}

#[tokio::test]
async fn unprotected_journals_can_toggle_details_in_multiselect_and_keep_selection() {
    let (mut app, mut ui) = journal_app(false).await;
    UICommand::EnterMultiSelectMode
        .execute(&mut ui, &mut app)
        .await
        .unwrap();
    app.selected_entries.insert(0);
    for hidden in [true, false] {
        ui.handle_input(&control('o'), &mut app).await.unwrap();
        assert_eq!(ui.is_details_hidden(), hidden);
        assert!(ui.entries_list.multi_select_mode);
        assert!(app.selected_entries.contains(&0));
        let screen = text(&render(&mut ui, &app, 160, 30));
        assert!(screen.contains(if hidden {
            "Show details: <Ctrl-o>"
        } else {
            "Hide details: <Ctrl-o>"
        }));
    }
}

#[tokio::test]
async fn ctrl_h_and_backspace_keep_editing_in_all_journals() {
    for protected in [false, true] {
        let (mut app, mut ui) = journal_app(protected).await;
        ui.change_active_control(ControlType::EntryContentTxt);
        ui.handle_input(&control('h'), &mut app).await.unwrap();
        assert_eq!(ui.active_control, ControlType::EntriesList);
        ui.change_active_control(ControlType::EntryContentTxt);
        ui.editor.set_entry_content("abc", &app);
        ui.editor.set_editor_mode(EditorMode::Insert);
        ui.handle_input(&key(KeyCode::End), &mut app).await.unwrap();
        ui.handle_input(&control('h'), &mut app).await.unwrap();
        ui.handle_input(&key(KeyCode::Backspace), &mut app)
            .await
            .unwrap();
        assert_eq!(ui.editor.get_content(), "a");
        assert!(!ui.is_details_hidden());
    }
}

#[tokio::test]
async fn concealed_quit_saves_or_discards_only_after_confirmation_and_cancel_preserves_popup() {
    for protected in [false, true] {
        for save in [true, false] {
            let (mut app, mut ui) = journal_app(protected).await;
            ui.editor.set_entry_content("DRAFT_TO_SAVE", &app);
            ui.show_err_msg("Private error".into());
            ui.toggle_details_hidden(&mut app);
            for code in [KeyCode::Char('q'), KeyCode::Esc] {
                assert_eq!(
                    ui.handle_input(&key(code), &mut app).await.unwrap(),
                    HandleInputReturnType::Handled
                );
            }
            assert!(ui.has_popup());
            assert!(ui.has_unsaved());
            assert!(ui.is_details_hidden());
            for code in [KeyCode::Char('q'), KeyCode::Char('y')] {
                assert_eq!(
                    ui.handle_input(&key(code), &mut app).await.unwrap(),
                    HandleInputReturnType::Handled
                );
            }
            assert_eq!(
                ui.handle_input(&key(KeyCode::Char(if save { 'y' } else { 'n' })), &mut app)
                    .await
                    .unwrap(),
                HandleInputReturnType::ExitApp
            );
            let entries = app.data_provide.load_all_entries().await.unwrap();
            assert_eq!(
                entries.iter().find(|entry| entry.id == 0).unwrap().content,
                if save { "DRAFT_TO_SAVE" } else { "Content 1" }
            );
        }
    }
}

#[tokio::test]
async fn concealed_quit_save_failure_keeps_draft_hidden_without_displaying_backend_errors() {
    let mut app = create_default_app();
    app.data_provide.journal_protected = true;
    app.load_entries().await.unwrap();
    let mut ui = UIComponents::new(Styles::default());
    ui.set_current_entry(Some(0), &mut app);
    ui.editor.set_entry_content("PRIVATE_DRAFT_CANARY", &app);
    ui.toggle_details_hidden(&mut app);
    ui.handle_input(&key(KeyCode::Char('q')), &mut app)
        .await
        .unwrap();
    app.data_provide.set_return_err(true);
    assert_eq!(
        ui.handle_input(&key(KeyCode::Char('y')), &mut app)
            .await
            .unwrap(),
        HandleInputReturnType::Handled
    );
    assert!(ui.has_unsaved());
    assert!(ui.is_details_hidden());
    let screen = text(&render(&mut ui, &app, 120, 30));
    assert!(!screen.contains("PRIVATE_DRAFT_CANARY"));
    assert!(!screen.contains("Test Error"));
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    app.data_provide.set_return_err(false);
    ui.handle_input(&key(KeyCode::Char('q')), &mut app)
        .await
        .unwrap();
    assert_eq!(
        ui.handle_input(&key(KeyCode::Char('y')), &mut app)
            .await
            .unwrap(),
        HandleInputReturnType::ExitApp
    );
}

#[tokio::test]
async fn concealed_unprotected_journal_cannot_open_an_external_editor() {
    let (mut app, mut ui) = journal_app(false).await;
    ui.handle_input(&control('o'), &mut app).await.unwrap();
    let before = ui.editor.get_content();
    let error = UICommand::EditInExternalEditor
        .execute(&mut ui, &mut app)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("Show details with Ctrl-O"));
    assert!(ui.is_details_hidden());
    assert_eq!(ui.editor.get_content(), before);
    assert!(!ui.has_unsaved());
}

#[tokio::test]
async fn protected_journal_requires_explicit_plaintext_export_and_clipboard_confirmation() {
    let (mut app, mut ui) = journal_app(true).await;
    app.settings.export.show_confirmation = false;
    for command in [
        UICommand::CopyOsClipboard,
        UICommand::CutOsClipboard,
        UICommand::ExportEntryContent,
    ] {
        command.execute(&mut ui, &mut app).await.unwrap();
        assert!(matches!(ui.popup_stack.last(), Some(Popup::MsgBox(_))));
        ui.handle_input(&key(KeyCode::Char('n')), &mut app)
            .await
            .unwrap();
        assert!(!ui.has_popup());
    }
    let error = UICommand::EditInExternalEditor
        .execute(&mut ui, &mut app)
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("External editing is unavailable")
    );
    ui.entries_list.multi_select_mode = true;
    app.selected_entries.insert(0);
    UICommand::MulSelExportEntries
        .execute(&mut ui, &mut app)
        .await
        .unwrap();
    assert!(matches!(ui.popup_stack.last(), Some(Popup::MsgBox(_))));
    ui.handle_input(&key(KeyCode::Char('n')), &mut app)
        .await
        .unwrap();
    assert!(!ui.has_popup());
}
