use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::app::test::create_default_app;

const ART_MARKER: &str = ".,;rrc%JkkZZZZZZkk%scr!;,.";

fn key(code: KeyCode) -> Input {
    Input::new(code, KeyModifiers::NONE)
}

async fn setup() -> (App<impl DataProvider>, UIComponents<'static>) {
    setup_for_journal(false).await
}

async fn setup_for_journal(protected: bool) -> (App<impl DataProvider>, UIComponents<'static>) {
    let mut app = create_default_app();
    app.data_provide.journal_protected = protected;
    app.settings.sync_os_clipboard = false;
    app.load_entries().await.unwrap();
    let mut ui = UIComponents::new(Styles::default());
    ui.set_current_entry(app.entries.first().map(|entry| entry.id), &mut app);
    ui.show_startup_artwork();
    (app, ui)
}

fn screen<D: DataProvider>(ui: &mut UIComponents<'_>, app: &App<D>) -> String {
    let mut terminal = Terminal::new(TestBackend::new(200, 64)).unwrap();
    terminal.draw(|frame| ui.render_ui(frame, app)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

#[tokio::test]
async fn navigation_keeps_artwork_until_enter_then_previews_entries_normally() {
    for enter in [
        key(KeyCode::Enter),
        Input::new(KeyCode::Char('m'), KeyModifiers::CONTROL),
    ] {
        let (mut app, mut ui) = setup().await;
        assert_eq!(app.current_entry_id, Some(1));
        assert!(screen(&mut ui, &app).contains(ART_MARKER));
        ui.handle_input(&key(KeyCode::Down), &mut app)
            .await
            .unwrap();
        assert_eq!(app.current_entry_id, Some(0));
        let opening = screen(&mut ui, &app);
        assert!(opening.contains(ART_MARKER));
        assert!(!opening.contains("Content 1"));
        assert!(!opening.contains("Content 2"));

        ui.handle_input(&enter, &mut app).await.unwrap();
        assert!(!ui.startup_artwork_visible);
        assert_eq!(ui.active_control, ControlType::EntryContentTxt);
        assert!(ui.editor.is_insert_mode());
        let opened = screen(&mut ui, &app);
        assert!(opened.contains("Content 1"));
        assert!(!opened.contains(ART_MARKER));

        ui.handle_input(&key(KeyCode::Esc), &mut app).await.unwrap();
        ui.handle_input(&key(KeyCode::Tab), &mut app).await.unwrap();
        ui.handle_input(&key(KeyCode::Up), &mut app).await.unwrap();
        assert_eq!(ui.active_control, ControlType::EntriesList);
        assert_eq!(app.current_entry_id, Some(1));
        let preview = screen(&mut ui, &app);
        assert!(preview.contains("Content 2"));
        assert!(!preview.contains(ART_MARKER));
    }
}

#[tokio::test]
async fn multi_select_enter_reveals_preview_and_toggles_selection() {
    for enter in [
        key(KeyCode::Enter),
        Input::new(KeyCode::Char('m'), KeyModifiers::CONTROL),
    ] {
        let (mut app, mut ui) = setup().await;
        ui.handle_input(&key(KeyCode::Char('v')), &mut app)
            .await
            .unwrap();
        ui.handle_input(&key(KeyCode::Down), &mut app)
            .await
            .unwrap();
        assert!(ui.entries_list.multi_select_mode);
        assert!(screen(&mut ui, &app).contains(ART_MARKER));
        assert!(!app.selected_entries.contains(&0));
        ui.handle_input(&enter, &mut app).await.unwrap();
        assert!(app.selected_entries.contains(&0));
        assert!(!ui.startup_artwork_visible);
        assert_eq!(ui.active_control, ControlType::EntriesList);
        assert!(!ui.editor.is_insert_mode());
        assert!(screen(&mut ui, &app).contains("Content 1"));
        ui.handle_input(&key(KeyCode::Up), &mut app).await.unwrap();
        assert!(screen(&mut ui, &app).contains("Content 2"));
    }
}

#[tokio::test]
async fn focus_shortcuts_cannot_edit_behind_startup_artwork() {
    let (mut app, mut ui) = setup().await;
    let content = ui.editor.get_content();
    for input in [
        key(KeyCode::Tab),
        key(KeyCode::BackTab),
        Input::new(KeyCode::Char('h'), KeyModifiers::CONTROL),
        key(KeyCode::Char('i')),
    ] {
        ui.handle_input(&input, &mut app).await.unwrap();
        assert_eq!(ui.active_control, ControlType::EntriesList);
        assert!(!ui.editor.is_insert_mode());
    }
    assert_eq!(ui.editor.get_content(), content);
    assert!(!ui.has_unsaved());
    assert!(screen(&mut ui, &app).contains(ART_MARKER));
}

#[tokio::test]
async fn dismissing_a_popup_does_not_dismiss_startup_artwork() {
    let (mut app, mut ui) = setup().await;
    ui.show_msg_box(
        MsgBoxType::Info("Example message".into()),
        MsgBoxActions::Ok,
        None,
    );
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(!ui.has_popup());
    assert!(ui.startup_artwork_visible);
    assert!(screen(&mut ui, &app).contains(ART_MARKER));
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(screen(&mut ui, &app).contains("Content 2"));
}

#[tokio::test]
async fn first_enter_on_locked_entry_still_requires_its_password() {
    let (mut app, mut ui) = setup().await;
    app.protect_note(
        1,
        "artwork password".to_owned().into(),
        "Private startup body".into(),
    )
    .await
    .unwrap();
    ui.set_current_entry(Some(1), &mut app);
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(!ui.startup_artwork_visible);
    assert!(app.current_is_locked());
    assert!(matches!(ui.popup_stack.last(), Some(Popup::Security(_))));
    assert!(!screen(&mut ui, &app).contains("Private startup body"));
    for character in "artwork password".chars() {
        ui.handle_input(&key(KeyCode::Char(character)), &mut app)
            .await
            .unwrap();
    }
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(!app.current_is_locked());
    assert_eq!(ui.active_control, ControlType::EntryContentTxt);
    assert!(screen(&mut ui, &app).contains("Private startup body"));
}

#[tokio::test]
async fn unlocking_through_security_menu_keeps_artwork_and_list_focus() {
    let (mut app, mut ui) = setup().await;
    app.protect_note(
        1,
        "artwork password".to_owned().into(),
        "Private startup body".into(),
    )
    .await
    .unwrap();
    ui.set_current_entry(Some(1), &mut app);
    ui.handle_input(&key(KeyCode::Char('L')), &mut app)
        .await
        .unwrap();
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    for character in "artwork password".chars() {
        ui.handle_input(&key(KeyCode::Char(character)), &mut app)
            .await
            .unwrap();
    }
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(!app.current_is_locked());
    assert!(!ui.has_popup());
    assert!(ui.startup_artwork_visible);
    assert_eq!(ui.active_control, ControlType::EntriesList);
    let opening = screen(&mut ui, &app);
    assert!(opening.contains(ART_MARKER));
    assert!(!opening.contains("Private startup body"));
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(screen(&mut ui, &app).contains("Private startup body"));
}

#[tokio::test]
async fn first_enter_preserves_hidden_details() {
    for protected in [false, true] {
        let (mut app, mut ui) = setup_for_journal(protected).await;
        let toggle_details = Input::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
        ui.handle_input(&toggle_details, &mut app).await.unwrap();
        assert!(ui.is_details_hidden());
        assert!(!screen(&mut ui, &app).contains("Title 2"));

        ui.handle_input(&toggle_details, &mut app).await.unwrap();
        let revealed = screen(&mut ui, &app);
        assert!(revealed.contains("Title 2"));
        assert!(revealed.contains(ART_MARKER));
        ui.handle_input(&toggle_details, &mut app).await.unwrap();

        ui.handle_input(&key(KeyCode::Enter), &mut app)
            .await
            .unwrap();
        assert!(!ui.startup_artwork_visible);
        assert!(ui.is_details_hidden());
        assert!(!screen(&mut ui, &app).contains("Content 2"));

        ui.handle_input(&toggle_details, &mut app).await.unwrap();
        assert!(!ui.is_details_hidden());
        let revealed = screen(&mut ui, &app);
        assert!(revealed.contains("Content 2"));
        assert!(!revealed.contains(ART_MARKER));
        assert!(!ui.has_unsaved());
    }
}

#[tokio::test]
async fn enter_in_empty_journal_allows_subsequent_entry_preview() {
    let (mut app, mut ui) = setup().await;
    app.entries.clear();
    ui.set_current_entry(None, &mut app);
    ui.handle_input(&key(KeyCode::Enter), &mut app)
        .await
        .unwrap();
    assert!(!ui.startup_artwork_visible);
    assert_eq!(ui.active_control, ControlType::EntriesList);
    assert!(!ui.editor.is_insert_mode());
    assert!(screen(&mut ui, &app).contains(ART_MARKER));
    app.load_entries().await.unwrap();
    ui.set_current_entry(Some(1), &mut app);
    assert!(screen(&mut ui, &app).contains("Content 2"));
}
