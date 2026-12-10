use super::*;
use crate::app::test::create_default_app;

const DATE_PRESET_EXAMPLES: [(DateFormat, &str); 6] = [
    (DateFormat::Default, "29-02-2024"),
    (DateFormat::DayMonthYearDots, "29.02.2024"),
    (DateFormat::DayMonthYearDashes, "29-02-2024"),
    (DateFormat::YearMonthDay, "2024-02-29"),
    (DateFormat::DayMonthYearSlashes, "29/02/2024"),
    (DateFormat::MonthDayYearSlashes, "02/29/2024"),
];

#[test]
fn tags_picker_keeps_its_cancel_shortcuts_visible_in_narrow_entry_dialogs() {
    use ratatui::{Terminal, backend::TestBackend};

    for (width, height) in [(42, 20), (31, 21)] {
        let mut popup = TagsPopup::new("saved tag", vec!["saved tag".into()]);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(text.contains("saved tag"));
        assert!(
            text.contains("<Ctrl-c>"),
            "Cancel shortcut clipped at {width} columns"
        );
        assert!(
            text.contains("Cancel"),
            "Cancel label clipped at {width} columns"
        );
    }
}

#[tokio::test]
async fn ctrl_m_confirms_from_each_field_without_inserting_a_newline() {
    for is_edit in [false, true] {
        let mut app = create_default_app();
        app.settings.show_entry_priority = true;
        app.load_entries().await.unwrap();
        app.current_entry_id = Some(1);
        for active in [
            ActiveText::Title,
            ActiveText::Mood,
            ActiveText::Prompt,
            ActiveText::Date,
            ActiveText::Priority,
            ActiveText::Tags,
        ] {
            if is_edit && active == ActiveText::Prompt {
                continue;
            }
            let mut popup = if is_edit {
                EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings)
            } else {
                EntryPopup::new_entry(&app.settings)
            };
            popup.title_txt = TextArea::new(vec!["Shortcut entry".into()]);
            popup.active_txt = active;
            let timestamp = popup.original_date.unwrap();
            let result = popup
                .handle_input(
                    &Input::new(KeyCode::Char('m'), KeyModifiers::CONTROL),
                    &mut app,
                )
                .await
                .unwrap();
            let id = if is_edit {
                assert_eq!(result, EntryPopupInputReturn::UpdateCurrentEntry);
                app.current_entry_id.unwrap()
            } else {
                let EntryPopupInputReturn::AddEntry(id) = result else {
                    panic!("Ctrl-M did not create the entry");
                };
                id
            };
            assert_eq!(app.get_entry(id).unwrap().title, "Shortcut entry");
            assert_eq!(app.get_entry(id).unwrap().date, timestamp);
            assert_eq!(popup.title_txt.lines(), ["Shortcut entry"]);
            assert_eq!(popup.date_txt.lines().len(), 1);
            assert_eq!(popup.priority_txt.lines().len(), 1);
            assert_eq!(popup.tags_txt.lines().len(), 1);
        }
    }
}

#[tokio::test]
async fn mood_is_optional_exclusive_and_between_title_and_date() {
    let mut app = create_default_app();
    let mut popup = EntryPopup::new_entry(&app.settings);
    assert_eq!(popup.mood, None);
    for (code, active, selected) in [
        (KeyCode::Tab, ActiveText::Mood, None),
        (KeyCode::Char(' '), ActiveText::Mood, Some(Mood::Low)),
        (KeyCode::Right, ActiveText::Mood, Some(Mood::Low)),
        (KeyCode::Char(' '), ActiveText::Mood, Some(Mood::Average)),
        (KeyCode::Right, ActiveText::Mood, Some(Mood::Average)),
        (KeyCode::Char(' '), ActiveText::Mood, Some(Mood::High)),
        (KeyCode::Char(' '), ActiveText::Mood, None),
        (KeyCode::Tab, ActiveText::Prompt, None),
        (KeyCode::Tab, ActiveText::Date, None),
        (KeyCode::BackTab, ActiveText::Prompt, None),
        (KeyCode::BackTab, ActiveText::Mood, None),
        (KeyCode::BackTab, ActiveText::Title, None),
    ] {
        popup
            .handle_input(&Input::new(code, KeyModifiers::NONE), &mut app)
            .await
            .unwrap();
        assert_eq!(popup.active_txt, active);
        assert_eq!(popup.mood, selected);
    }
}

#[tokio::test]
async fn validation_focuses_invalid_fields_so_they_are_visible_when_the_form_scrolls() {
    let mut app = create_default_app();
    let mut popup = EntryPopup::new_entry(&app.settings);
    popup.active_txt = ActiveText::Tags;
    popup.date_txt = TextArea::new(vec!["invalid".into()]);
    popup.handle_confirm(&mut app).await.unwrap();
    assert_eq!(popup.active_txt, ActiveText::Title);
    popup.title_txt = TextArea::new(vec!["A title".into()]);
    popup.active_txt = ActiveText::Tags;
    popup.handle_confirm(&mut app).await.unwrap();
    assert_eq!(popup.active_txt, ActiveText::Date);
}

#[tokio::test]
async fn hidden_mood_survives_editing_and_draft_recovery_without_replacing_prompt() {
    let mut app = create_default_app();
    let id = app
        .add_entry(
            "Reflection".into(),
            Utc::now(),
            vec![],
            None,
            Some(Mood::Low),
            true,
        )
        .await
        .unwrap();
    app.current_entry_id = Some(id);
    let before = app.get_current_entry().unwrap().clone();
    app.settings.show_entry_mood = false;
    let mut popup = EntryPopup::from_entry(&before, &app.settings);
    popup
        .handle_input(&Input::new(KeyCode::Tab, KeyModifiers::NONE), &mut app)
        .await
        .unwrap();
    assert_eq!(popup.active_txt, ActiveText::Date);
    let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
    assert!(!restored.show_mood);
    restored.handle_confirm(&mut app).await.unwrap();
    assert_eq!(app.get_current_entry(), Some(&before));

    app.settings.show_entry_mood = true;
    let mut popup = EntryPopup::from_entry(&before, &app.settings);
    popup.active_txt = ActiveText::Mood;
    popup.mood = Some(Mood::Average);
    popup.mood_focus = 1;
    let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
    assert_eq!(restored.mood, Some(Mood::Average));
    assert_eq!(restored.mood_focus, 1);
    assert_eq!(restored.active_txt, ActiveText::Mood);
    restored.handle_confirm(&mut app).await.unwrap();
    let after = app.get_current_entry().unwrap();
    assert_eq!(after.mood, Some(Mood::Average));
    assert_eq!(after.journal_prompt, before.journal_prompt);
}

#[test]
fn mood_choices_and_the_focused_field_remain_visible_in_small_terminals() {
    use ratatui::{Terminal, backend::TestBackend};
    for (width, height) in [(180, 50), (80, 24), (60, 18), (31, 18)] {
        let mut popup = EntryPopup::new_entry(&Settings {
            show_entry_priority: true,
            ..Settings::default()
        });
        popup.mood = Some(Mood::Average);
        popup.mood_focus = 1;
        for (active, label) in [
            (ActiveText::Title, "Title"),
            (ActiveText::Mood, "How is your mood"),
            (ActiveText::Prompt, "Would you like"),
            (ActiveText::Date, "Date"),
            (ActiveText::Tags, "Tags"),
            (ActiveText::Priority, "Priority"),
        ] {
            popup.active_txt = active;
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
                .unwrap();
            let text: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(text.contains(label), "Missing {label} at {width}x{height}");
            assert!(text.contains("confirm") || text.contains("Confirm"));
            assert!(text.contains("cancel") || text.contains("Cancel"));
            assert_eq!(
                text.contains("Press Space to select"),
                matches!(popup.active_txt, ActiveText::Mood | ActiveText::Prompt)
            );
            if popup.active_txt == ActiveText::Mood {
                assert!(text.contains("How is your mood"));
                for choice in ["[ ] Low", "[x] Average", "[ ] High"] {
                    assert!(
                        text.contains(choice),
                        "Missing {choice} at {width}x{height}"
                    );
                }
                assert!(!text.contains("Medium"));
            }
            if popup.active_txt == ActiveText::Prompt {
                assert!(text.contains("[x] Yes [ ] No"));
            }
        }
    }
}

#[test]
fn date_field_label_and_value_follow_time_settings_in_new_and_edit_dialogs() {
    use ratatui::{Terminal, backend::TestBackend};

    for (show_time, format, pattern, label) in [
        (false, EntryTimeFormat::TwelveHour, "%d-%m-%Y", "Date"),
        (
            true,
            EntryTimeFormat::TwentyFourHour,
            "%d-%m-%Y %H:%M",
            "Date and Time",
        ),
        (
            true,
            EntryTimeFormat::TwelveHour,
            "%d-%m-%Y %I:%M %P",
            "Date and Time",
        ),
    ] {
        let settings = Settings {
            show_entry_time: show_time,
            entry_time_format: format,
            ..Settings::default()
        };
        for hour in [0, 12, 22] {
            let timestamp = Local
                .with_ymd_and_hms(2026, 11, 1, hour, 9, 42)
                .earliest()
                .unwrap();
            let entry = Entry::new(
                7,
                timestamp.with_timezone(&Utc),
                "Example".into(),
                String::new(),
                vec![],
                None,
            );
            for mut popup in [
                EntryPopup::new_entry(&settings),
                EntryPopup::from_entry(&entry, &settings),
            ] {
                let expected = popup
                    .original_date
                    .unwrap()
                    .with_timezone(&Local)
                    .format(pattern)
                    .to_string();
                assert_eq!(popup.date_txt.lines(), [expected.as_str()]);
                let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
                terminal
                    .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
                    .unwrap();
                let text: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                assert!(text.contains(&format!("{label}─")), "{text}");
                assert!(text.contains(&expected));
                assert_eq!(text.contains("Date and Time"), show_time);

                popup.date_txt = TextArea::new(vec!["invalid".into()]);
                popup.validate_date();
                terminal
                    .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
                    .unwrap();
                let text: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                assert!(text.contains(&format!("{label} : ")));
            }
        }
    }
}

#[tokio::test]
async fn edited_times_use_selected_format_and_survive_snapshot_retry_and_reload() {
    for (format, text, hour) in [
        (EntryTimeFormat::TwentyFourHour, "01-11-2026 00:09", 0),
        (EntryTimeFormat::TwentyFourHour, "01-11-2026 22:09", 22),
        (EntryTimeFormat::TwelveHour, "01-11-2026 12:09 am", 0),
        (EntryTimeFormat::TwelveHour, "01-11-2026 12:09 pm", 12),
        (EntryTimeFormat::TwelveHour, "01-11-2026 10:09 pm", 22),
        (EntryTimeFormat::TwelveHour, "01-11-2026 10:09 PM", 22),
    ] {
        let mut app = create_default_app();
        app.load_entries().await.unwrap();
        app.current_entry_id = Some(1);
        app.settings.entry_time_format = format;
        for is_new in [false, true] {
            let mut popup = if is_new {
                EntryPopup::new_entry(&app.settings)
            } else {
                EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings)
            };
            if is_new {
                // Exercise a changed minute even when the test runs at the entered time.
                popup.original_date = Some(Utc.with_ymd_and_hms(2000, 1, 1, 0, 0, 0).unwrap());
            }
            popup.title_txt = TextArea::new(vec!["Timed entry".into()]);
            popup.date_txt = TextArea::new(vec![text.into()]);
            let mut popup = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
            assert_eq!(popup.time_format, Some(format));
            app.data_provide.set_return_err(true);
            assert!(popup.handle_confirm(&mut app).await.is_err());
            app.data_provide.set_return_err(false);
            let id = match popup.handle_confirm(&mut app).await.unwrap() {
                EntryPopupInputReturn::AddEntry(id) => id,
                EntryPopupInputReturn::UpdateCurrentEntry => app.current_entry_id.unwrap(),
                EntryPopupInputReturn::KeepPopup | EntryPopupInputReturn::Cancel => {
                    panic!("valid time rejected: {text}")
                }
            };
            app.load_entries().await.unwrap();
            let expected = Local
                .with_ymd_and_hms(2026, 11, 1, hour, 9, 0)
                .earliest()
                .unwrap()
                .with_timezone(&Utc);
            assert_eq!(app.get_entry(id).unwrap().date, expected);
        }
    }
}

#[tokio::test]
async fn invalid_times_keep_the_form_and_saved_entry_unchanged() {
    for (format, inputs) in [
        (
            EntryTimeFormat::TwentyFourHour,
            vec![
                "01-11-2026",
                "01-11-2026 24:00",
                "01-11-2026 22:60",
                "31-11-2026 22:09",
                "01-11-2026 10:09 pm",
            ],
        ),
        (
            EntryTimeFormat::TwelveHour,
            vec![
                "01-11-2026",
                "01-11-2026 10:09",
                "01-11-2026 00:09 am",
                "01-11-2026 13:09 pm",
                "01-11-2026 10:60 pm",
            ],
        ),
    ] {
        let mut app = create_default_app();
        app.load_entries().await.unwrap();
        app.current_entry_id = Some(1);
        app.settings.entry_time_format = format;
        let original = app.get_current_entry().unwrap().clone();
        for text in inputs {
            let mut popup = EntryPopup::from_entry(&original, &app.settings);
            popup.title_txt = TextArea::new(vec!["Unsaved title".into()]);
            popup.date_txt = TextArea::new(vec![text.into()]);
            assert_eq!(
                popup
                    .handle_input(
                        &Input::new(KeyCode::Char('m'), KeyModifiers::CONTROL),
                        &mut app
                    )
                    .await
                    .unwrap(),
                EntryPopupInputReturn::KeepPopup,
                "{text}"
            );
            assert!(!popup.date_err_msg.is_empty());
            assert_eq!(popup.date_txt.lines(), [text]);
            assert_eq!(popup.title_txt.lines(), ["Unsaved title"]);
            assert_eq!(app.get_current_entry(), Some(&original));
        }
    }
}

#[tokio::test]
async fn older_date_only_snapshots_restore_without_reinterpreting_the_input() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let original = app.get_current_entry().unwrap().clone();
    app.settings.show_entry_time = false;
    let popup = EntryPopup::from_entry(&original, &app.settings);
    let mut snapshot: serde_json::Value = serde_json::from_str(&popup.snapshot().unwrap()).unwrap();
    snapshot.as_object_mut().unwrap().remove("time_format");
    snapshot.as_object_mut().unwrap().remove("date_format");
    app.settings.show_entry_time = true;
    app.settings.date_format = DateFormat::MonthDayYearSlashes;
    let mut restored = EntryPopup::from_snapshot(&snapshot.to_string()).unwrap();
    assert_eq!(restored.time_format, None);
    assert_eq!(restored.date_format, DateFormat::Default);
    assert_eq!(restored.date_txt.lines(), popup.date_txt.lines());
    assert_eq!(
        restored.handle_confirm(&mut app).await.unwrap(),
        EntryPopupInputReturn::UpdateCurrentEntry
    );
    assert_eq!(app.get_current_entry(), Some(&original));
}

#[test]
fn date_presets_render_with_time_controls_in_normal_and_compact_dialogs() {
    use ratatui::{Terminal, backend::TestBackend};

    let timestamp = Local.with_ymd_and_hms(2024, 2, 29, 22, 9, 42).unwrap();
    let entry = Entry::new(
        7,
        timestamp.with_timezone(&Utc),
        "Example".into(),
        String::new(),
        vec![],
        None,
    );
    for (date_format, date) in DATE_PRESET_EXAMPLES {
        for (show_entry_time, entry_time_format, suffix) in [
            (false, EntryTimeFormat::TwentyFourHour, ""),
            (true, EntryTimeFormat::TwentyFourHour, " 22:09"),
            (true, EntryTimeFormat::TwelveHour, " 10:09 pm"),
        ] {
            let settings = Settings {
                date_format,
                show_entry_time,
                entry_time_format,
                ..Settings::default()
            };
            let mut popup = EntryPopup::from_entry(&entry, &settings);
            let expected = format!("{date}{suffix}");
            assert_eq!(popup.date_txt.lines(), [expected.as_str()]);
            assert!(popup.parse_date().is_ok());
            popup.active_txt = ActiveText::Date;
            for (width, height) in [(80, 24), (31, 18)] {
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal
                    .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
                    .unwrap();
                let text: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                assert!(text.contains("Date"));
                assert_eq!(text.contains("Date and Time"), show_entry_time);
                assert!(text.contains("Confirm") || text.contains("confirm"));
                assert!(text.contains("Cancel") || text.contains("cancel"));
                if width == 80 {
                    assert!(text.contains(&expected), "{date_format:?}: {text}");
                }
            }
        }
    }
}

#[tokio::test]
async fn date_presets_survive_settings_changes_without_reinterpreting_recovered_drafts() {
    let mut app = create_default_app();
    let timestamp = Local
        .with_ymd_and_hms(2024, 4, 3, 22, 9, 42)
        .unwrap()
        .with_nanosecond(123_456_789)
        .unwrap()
        .with_timezone(&Utc);
    let id = app
        .add_entry(
            "Reflection".into(),
            timestamp,
            vec!["saved tag".into()],
            Some(3),
            Some(Mood::Low),
            true,
        )
        .await
        .unwrap();
    app.current_entry_id = Some(id);
    let before = app.get_current_entry().unwrap().clone();

    for (date_format, _) in DATE_PRESET_EXAMPLES {
        for (show_time, time_format) in [
            (false, EntryTimeFormat::TwentyFourHour),
            (true, EntryTimeFormat::TwentyFourHour),
            (true, EntryTimeFormat::TwelveHour),
        ] {
            app.settings.date_format = date_format;
            app.settings.show_entry_time = show_time;
            app.settings.entry_time_format = time_format;
            let popup = EntryPopup::from_entry(&before, &app.settings);
            let snapshot = popup.snapshot().unwrap();
            app.settings.date_format = if date_format == DateFormat::MonthDayYearSlashes {
                DateFormat::DayMonthYearSlashes
            } else {
                DateFormat::MonthDayYearSlashes
            };
            app.settings.show_entry_time = !show_time;
            app.settings.entry_time_format = EntryTimeFormat::TwelveHour;
            let mut restored = EntryPopup::from_snapshot(&snapshot).unwrap();
            assert_eq!(restored.date_format, date_format);
            assert_eq!(restored.time_format, show_time.then_some(time_format));
            assert_eq!(restored.date_txt.lines(), popup.date_txt.lines());
            assert_eq!(
                restored.handle_confirm(&mut app).await.unwrap(),
                EntryPopupInputReturn::UpdateCurrentEntry
            );
            app.load_entries().await.unwrap();
            assert_eq!(app.get_current_entry(), Some(&before));
        }
    }
}

#[tokio::test]
async fn new_entry_date_presets_parse_dates_and_times_after_snapshot_and_save_retry() {
    for (date_format, date) in DATE_PRESET_EXAMPLES {
        for (show_time, time_format, suffix, hour) in [
            (false, EntryTimeFormat::TwentyFourHour, "", 0),
            (true, EntryTimeFormat::TwentyFourHour, " 22:09", 22),
            (true, EntryTimeFormat::TwelveHour, " 10:09 pm", 22),
        ] {
            let mut app = create_default_app();
            app.settings.date_format = date_format;
            app.settings.show_entry_time = show_time;
            app.settings.entry_time_format = time_format;
            let mut popup = EntryPopup::new_entry(&app.settings);
            popup.title_txt = TextArea::new(vec!["Preset draft".into()]);
            popup.original_date = Some(Utc.with_ymd_and_hms(2000, 1, 1, 0, 0, 0).unwrap());
            popup.date_txt = TextArea::new(vec![format!("{date}{suffix}")]);
            popup.mood = Some(Mood::Average);
            let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
            app.settings.date_format = DateFormat::Default;
            app.data_provide.set_return_err(true);
            assert!(restored.handle_confirm(&mut app).await.is_err());
            app.data_provide.set_return_err(false);
            let EntryPopupInputReturn::AddEntry(id) =
                restored.handle_confirm(&mut app).await.unwrap()
            else {
                panic!("preset date was rejected: {date}{suffix}");
            };
            app.load_entries().await.unwrap();
            let entry = app.get_entry(id).unwrap();
            assert_eq!(
                entry.date,
                Local
                    .with_ymd_and_hms(2024, 2, 29, hour, if show_time { 9 } else { 0 }, 0)
                    .unwrap()
                    .with_timezone(&Utc)
            );
            assert_eq!(entry.mood, Some(Mood::Average));
            assert!(entry.journal_prompt.is_some());
        }
    }
}

#[tokio::test]
async fn invalid_date_presets_keep_the_draft_and_saved_entry_unchanged() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let original = app.get_current_entry().unwrap().clone();
    for (date_format, text) in [
        (DateFormat::YearMonthDay, "2023-02-29 12:15"),
        (DateFormat::YearMonthDay, "2024-02-29 24:15"),
        (DateFormat::DayMonthYearDots, "29-02-2024 12:15"),
        (DateFormat::DayMonthYearSlashes, "04/31/2024 12:15"),
        (DateFormat::MonthDayYearSlashes, "29/02/2024 12:15"),
        (DateFormat::MonthDayYearSlashes, "02/29/2023 12:15"),
    ] {
        app.settings.date_format = date_format;
        let mut popup = EntryPopup::from_entry(&original, &app.settings);
        popup.title_txt = TextArea::new(vec!["Unsaved title".into()]);
        popup.date_txt = TextArea::new(vec![text.into()]);
        let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
        assert_eq!(
            restored.handle_confirm(&mut app).await.unwrap(),
            EntryPopupInputReturn::KeepPopup
        );
        assert_eq!(restored.active_txt, ActiveText::Date);
        assert!(!restored.date_err_msg.is_empty());
        assert_eq!(restored.title_txt.lines(), ["Unsaved title"]);
        assert_eq!(restored.date_txt.lines(), [text]);
        assert_eq!(app.get_current_entry(), Some(&original));
    }
}

#[test]
fn date_preset_auto_titles_follow_the_format_and_custom_titles_stay_literal() {
    for (date_format, _) in DATE_PRESET_EXAMPLES {
        let mut settings: Settings = toml::from_str("auto_title = { kind = 'date' }").unwrap();
        settings.date_format = date_format;
        let before = date_format.format_input(Local::now().date_naive());
        let popup = EntryPopup::new_entry(&settings);
        let after = date_format.format_input(Local::now().date_naive());
        assert!([before, after].contains(&popup.title_txt.lines()[0]));

        settings.auto_title = toml::from_str::<Settings>("auto_title = 'Journal %Y-%m-%d 🌿'")
            .unwrap()
            .auto_title;
        assert_eq!(
            EntryPopup::new_entry(&settings).title_txt.lines(),
            ["Journal %Y-%m-%d 🌿"]
        );
    }
}

#[tokio::test]
async fn date_presets_preserve_signed_and_expanded_year_timestamps() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    for year in [-262_143, -10_000, -1, 0, 10_000, 262_142] {
        let timestamp = Utc
            .with_ymd_and_hms(year, 6, 15, 12, 34, 56)
            .unwrap()
            .with_nanosecond(123_456_789)
            .unwrap();
        app.update_current_entry_attributes("Imported".into(), timestamp, vec![], None, None)
            .await
            .unwrap();
        for (date_format, _) in DATE_PRESET_EXAMPLES {
            for show_time in [false, true] {
                app.settings.date_format = date_format;
                app.settings.show_entry_time = show_time;
                let mut popup =
                    EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
                assert!(popup.date_err_msg.is_empty(), "{year}, {date_format:?}");
                popup.title_txt = TextArea::new(vec!["Edited title".into()]);
                assert_eq!(
                    popup.handle_confirm(&mut app).await.unwrap(),
                    EntryPopupInputReturn::UpdateCurrentEntry
                );
                assert_eq!(app.get_current_entry().unwrap().date, timestamp);
            }
        }
    }
}

#[tokio::test]
async fn editing_metadata_preserves_the_full_original_timestamp() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let timestamp = "2026-10-23T19:42:18.123456789+10:00"
        .parse::<DateTime<backend::datetime::FixedOffset>>()
        .unwrap()
        .with_timezone(&Utc);
    app.update_current_entry_attributes("Imported".into(), timestamp, vec![], None, None)
        .await
        .unwrap();

    for (show_time, format) in [
        (false, EntryTimeFormat::TwentyFourHour),
        (true, EntryTimeFormat::TwentyFourHour),
        (true, EntryTimeFormat::TwelveHour),
    ] {
        app.settings.show_entry_time = show_time;
        app.settings.entry_time_format = format;
        let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
        popup.title_txt = TextArea::new(vec!["Edited title".into()]);
        popup.tags_txt = TextArea::new(vec!["first, second".into()]);
        popup.priority_txt = TextArea::new(vec!["3".into()]);
        assert_eq!(
            popup.handle_confirm(&mut app).await.unwrap(),
            EntryPopupInputReturn::UpdateCurrentEntry
        );
        app.load_entries().await.unwrap();
        assert_eq!(app.get_current_entry().unwrap().date, timestamp);
    }

    let entry = app.get_current_entry().unwrap();
    assert_eq!(entry.date, timestamp);
    assert_eq!(entry.title, "Edited title");
    assert_eq!(entry.tags, ["first", "second"]);
    assert_eq!(entry.priority, Some(3));
    app.load_entries().await.unwrap();
    assert_eq!(app.get_current_entry().unwrap().date, timestamp);
}

#[test]
fn calendar_input_preserves_leap_year_and_clock_format_rules() {
    let mut popup = EntryPopup::new_entry(&Settings::default());
    for (format, text, expected_hour) in [
        (EntryTimeFormat::TwentyFourHour, "29-02-2024 00:15", 0),
        (EntryTimeFormat::TwentyFourHour, "29-02-2024 23:15", 23),
        (EntryTimeFormat::TwelveHour, "29-02-2024 12:15 am", 0),
        (EntryTimeFormat::TwelveHour, "29-02-2024 12:15 pm", 12),
        (EntryTimeFormat::TwelveHour, "29-02-2024 11:15 pm", 23),
    ] {
        popup.time_format = Some(format);
        popup.date_txt = TextArea::new(vec![text.into()]);
        let (date, time) = popup.parse_date().unwrap();
        let time = time.unwrap();
        assert_eq!((date.year(), date.month(), date.day()), (2024, 2, 29));
        assert_eq!((time.hour(), time.minute()), (expected_hour, 15));
    }
    for (format, text) in [
        (EntryTimeFormat::TwentyFourHour, "29-02-2023 12:15"),
        (EntryTimeFormat::TwentyFourHour, "31-04-2024 12:15"),
        (EntryTimeFormat::TwentyFourHour, "29-02-2024 24:15"),
        (EntryTimeFormat::TwentyFourHour, "29-02-2024 23:60"),
        (EntryTimeFormat::TwelveHour, "29-02-2024 00:15 am"),
        (EntryTimeFormat::TwelveHour, "29-02-2024 13:15 pm"),
        (EntryTimeFormat::TwelveHour, "29-02-2024 12:15"),
    ] {
        popup.time_format = Some(format);
        popup.date_txt = TextArea::new(vec![text.into()]);
        assert!(popup.parse_date().is_err(), "accepted {text}");
    }
}

#[tokio::test]
async fn changing_the_calendar_date_uses_local_midnight_on_the_new_day() {
    let mut app = create_default_app();
    app.settings.show_entry_time = false;
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
    popup.date_txt = TextArea::new(vec!["23-10-2026".into()]);
    popup.handle_confirm(&mut app).await.unwrap();
    assert_eq!(
        app.get_current_entry().unwrap().date,
        Local
            .with_ymd_and_hms(2026, 10, 23, 0, 0, 0)
            .unwrap()
            .with_timezone(&Utc)
    );
}

#[tokio::test]
async fn calendar_date_selection_handles_local_midnight_transitions_without_panicking() {
    let mut app = create_default_app();
    app.settings.show_entry_time = false;
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let original = app.get_current_entry().unwrap().clone();
    let mut popup = EntryPopup::from_entry(&original, &app.settings);
    popup.date_txt = TextArea::new(vec!["04-11-2018".into()]);
    // This midnight was skipped in Brazil; the day began at 01:00 instead.
    match Local
        .with_ymd_and_hms(2018, 11, 4, 0, 0, 0)
        .earliest()
        .or_else(|| Local.with_ymd_and_hms(2018, 11, 4, 1, 0, 0).earliest())
    {
        Some(start) => {
            assert_eq!(
                popup.handle_confirm(&mut app).await.unwrap(),
                EntryPopupInputReturn::UpdateCurrentEntry
            );
            assert_eq!(
                app.get_current_entry().unwrap().date,
                start.with_timezone(&Utc)
            );
        }
        None => {
            assert_eq!(
                popup.handle_confirm(&mut app).await.unwrap(),
                EntryPopupInputReturn::KeepPopup
            );
            assert!(!popup.date_err_msg.is_empty());
            assert_eq!(app.get_current_entry(), Some(&original));
        }
    }
}

#[cfg(unix)]
#[tokio::test]
async fn local_calendar_days_handle_clock_changes_in_isolated_timezones() {
    const CHILD_ENV: &str = "MYNA_ENTRY_TIME_TEST_ZONE";
    if let std::result::Result::Ok(zone) = std::env::var(CHILD_ENV) {
        let (date, expected) = match zone.as_str() {
            "America/Sao_Paulo" => ("2018-11-04", Some("2018-11-04T03:00:00Z")),
            "America/Havana" => ("2020-11-01", Some("2020-11-01T04:00:00Z")),
            "Asia/Kathmandu" => ("1986-01-01", Some("1985-12-31T18:30:00Z")),
            "Africa/Monrovia" => ("1972-01-07", Some("1972-01-07T00:44:30Z")),
            "Pacific/Apia" => ("2011-12-30", None),
            "America/New_York" => ("2024-03-10", Some("2024-03-10T05:00:00Z")),
            "Australia/Lord_Howe" => ("2024-10-06", Some("2024-10-05T13:30:00Z")),
            _ => panic!("unexpected test timezone"),
        };
        let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
        let expected = expected.map(|value| value.parse::<DateTime<Utc>>().unwrap());
        assert_eq!(local_day_start(date), expected, "{zone}");
        let mut app = create_default_app();
        app.settings.show_entry_time = false;
        app.load_entries().await.unwrap();
        app.current_entry_id = Some(1);
        let original = app.get_current_entry().unwrap().clone();
        let mut popup = EntryPopup::from_entry(&original, &app.settings);
        popup.title_txt = TextArea::new(vec!["Unsaved title".into()]);
        popup.date_txt = TextArea::new(vec![date.format("%d-%m-%Y").to_string()]);
        let result = popup.handle_confirm(&mut app).await.unwrap();
        if let Some(expected) = expected {
            assert_eq!(result, EntryPopupInputReturn::UpdateCurrentEntry);
            assert_eq!(app.get_current_entry().unwrap().date, expected);
        } else {
            assert_eq!(result, EntryPopupInputReturn::KeepPopup);
            assert!(!popup.date_err_msg.is_empty());
            assert_eq!(app.get_current_entry(), Some(&original));
            assert_eq!(popup.title_txt.lines(), ["Unsaved title"]);
            popup.date_txt = TextArea::new(vec!["31-12-2011".into()]);
            assert_eq!(
                popup.handle_confirm(&mut app).await.unwrap(),
                EntryPopupInputReturn::UpdateCurrentEntry
            );
            assert_eq!(app.get_current_entry().unwrap().title, "Unsaved title");
        }
        if zone == "America/Havana" {
            let repeated_time = "2020-11-01T05:30:00Z".parse::<DateTime<Utc>>().unwrap();
            app.update_current_entry_attributes(
                "Second occurrence".into(),
                repeated_time,
                vec![],
                None,
                None,
            )
            .await
            .unwrap();
            let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
            popup.title_txt = TextArea::new(vec!["Edited".into()]);
            popup.handle_confirm(&mut app).await.unwrap();
            assert_eq!(app.get_current_entry().unwrap().date, repeated_time);
        }

        app.settings.show_entry_time = true;
        let (invalid, valid, expected) = match zone.as_str() {
            "America/Sao_Paulo" => (
                Some("04-11-2018 00:30"),
                "04-11-2018 01:00",
                "2018-11-04T03:00:00Z",
            ),
            "America/Havana" => (None, "01-11-2020 00:30", "2020-11-01T04:30:00Z"),
            "Asia/Kathmandu" => (
                Some("01-01-1986 00:00"),
                "01-01-1986 00:15",
                "1985-12-31T18:30:00Z",
            ),
            "Africa/Monrovia" => (
                Some("07-01-1972 00:44"),
                "07-01-1972 00:45",
                "1972-01-07T00:45:00Z",
            ),
            "Pacific/Apia" => (
                Some("30-12-2011 12:00"),
                "31-12-2011 00:00",
                "2011-12-30T10:00:00Z",
            ),
            "America/New_York" => (
                Some("10-03-2024 02:30"),
                "10-03-2024 03:00",
                "2024-03-10T07:00:00Z",
            ),
            "Australia/Lord_Howe" => (
                Some("06-10-2024 02:15"),
                "06-10-2024 02:30",
                "2024-10-05T15:30:00Z",
            ),
            _ => unreachable!(),
        };
        let mut popup = EntryPopup::new_entry(&app.settings);
        popup.title_txt = TextArea::new(vec!["Timed draft".into()]);
        if let Some(invalid) = invalid {
            let before = app.get_current_entry().unwrap().clone();
            popup.date_txt = TextArea::new(vec![invalid.into()]);
            assert_eq!(
                popup.handle_confirm(&mut app).await.unwrap(),
                EntryPopupInputReturn::KeepPopup
            );
            assert_eq!(
                popup.date_err_msg,
                "This time does not exist in your local timezone"
            );
            assert_eq!(app.get_current_entry(), Some(&before));
            assert_eq!(popup.title_txt.lines(), ["Timed draft"]);
        }
        popup.date_txt = TextArea::new(vec![valid.into()]);
        let EntryPopupInputReturn::AddEntry(id) = popup.handle_confirm(&mut app).await.unwrap()
        else {
            panic!("valid local time was rejected in {zone}");
        };
        assert_eq!(
            app.get_entry(id).unwrap().date,
            expected.parse::<DateTime<Utc>>().unwrap()
        );

        for date_format in [DateFormat::YearMonthDay, DateFormat::MonthDayYearSlashes] {
            app.settings.date_format = date_format;
            let format_input = |text: &str| {
                let (date, clock) = text.split_once(' ').unwrap();
                let date = DateFormat::Default.parse_input(date).unwrap();
                format!("{} {clock}", date_format.format_input(date))
            };
            let mut popup = EntryPopup::new_entry(&app.settings);
            popup.title_txt = TextArea::new(vec!["Preset timed draft".into()]);
            if let Some(invalid) = invalid {
                let before = app.get_current_entry().unwrap().clone();
                popup.date_txt = TextArea::new(vec![format_input(invalid)]);
                assert_eq!(
                    popup.handle_confirm(&mut app).await.unwrap(),
                    EntryPopupInputReturn::KeepPopup
                );
                assert_eq!(
                    popup.date_err_msg,
                    "This time does not exist in your local timezone"
                );
                assert_eq!(app.get_current_entry(), Some(&before));
            }
            popup.date_txt = TextArea::new(vec![format_input(valid)]);
            let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
            let EntryPopupInputReturn::AddEntry(id) =
                restored.handle_confirm(&mut app).await.unwrap()
            else {
                panic!("valid {date_format:?} local time was rejected in {zone}");
            };
            assert_eq!(
                app.get_entry(id).unwrap().date,
                expected.parse::<DateTime<Utc>>().unwrap()
            );
        }

        if zone == "America/Havana" {
            let repeated = "2020-11-01T05:30:47.123456789Z"
                .parse::<DateTime<Utc>>()
                .unwrap();
            app.update_current_entry_attributes(
                "Second occurrence".into(),
                repeated,
                vec![],
                None,
                None,
            )
            .await
            .unwrap();
            for format in [EntryTimeFormat::TwentyFourHour, EntryTimeFormat::TwelveHour] {
                app.settings.entry_time_format = format;
                let popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
                let mut popup = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
                popup.title_txt = TextArea::new(vec!["Same repeated minute".into()]);
                popup.handle_confirm(&mut app).await.unwrap();
                assert_eq!(app.get_current_entry().unwrap().date, repeated);
            }
        }
        if zone == "America/New_York" {
            let repeated =
                NaiveDateTime::parse_from_str("03-11-2024 01:30", "%d-%m-%Y %H:%M").unwrap();
            assert_eq!(
                local_instant(repeated),
                Some("2024-11-03T05:30:00Z".parse::<DateTime<Utc>>().unwrap())
            );
            let second_occurrence = "2024-11-03T06:30:47.123456789Z"
                .parse::<DateTime<Utc>>()
                .unwrap();
            app.update_current_entry_attributes(
                "Second occurrence".into(),
                second_occurrence,
                vec![],
                None,
                None,
            )
            .await
            .unwrap();
            for format in [EntryTimeFormat::TwentyFourHour, EntryTimeFormat::TwelveHour] {
                app.settings.entry_time_format = format;
                let mut popup =
                    EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
                popup.title_txt = TextArea::new(vec!["Edited during repeated hour".into()]);
                popup.handle_confirm(&mut app).await.unwrap();
                assert_eq!(app.get_current_entry().unwrap().date, second_occurrence);
            }
        }
        return;
    }

    for zone in [
        "America/Sao_Paulo",
        "America/Havana",
        "Asia/Kathmandu",
        "Africa/Monrovia",
        "Pacific/Apia",
        "America/New_York",
        "Australia/Lord_Howe",
    ] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "app::ui::entry_popup::tests::local_calendar_days_handle_clock_changes_in_isolated_timezones", "--nocapture"])
            .env("TZ", zone)
            .env(CHILD_ENV, zone)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{zone}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("test result: ok. 1 passed;"));
    }
}

#[tokio::test]
async fn failed_metadata_save_can_retry_without_losing_the_timestamp() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let original = app.get_current_entry().unwrap().clone();
    let mut popup = EntryPopup::from_entry(&original, &app.settings);
    popup.title_txt = TextArea::new(vec!["Retry title".into()]);
    app.data_provide.set_return_err(true);
    assert!(popup.handle_confirm(&mut app).await.is_err());
    assert_eq!(app.get_current_entry(), Some(&original));

    app.data_provide.set_return_err(false);
    popup.handle_confirm(&mut app).await.unwrap();
    let entry = app.get_current_entry().unwrap();
    assert_eq!(entry.title, "Retry title");
    assert_eq!(entry.date, original.date);
}

#[tokio::test]
async fn remembered_custom_text_does_not_override_title_mode_or_allow_empty_titles() {
    let mut app = create_default_app();
    app.settings = toml::from_str("custom_title = 'Remembered title'\n").unwrap();
    let mut popup = EntryPopup::new_entry(&app.settings);
    assert_eq!(popup.title_txt.lines(), [""]);
    assert!(matches!(
        popup.handle_confirm(&mut app).await.unwrap(),
        EntryPopupInputReturn::KeepPopup
    ));
    assert!(!popup.title_err_msg.is_empty());
    assert!(app.entries.is_empty());

    app.settings.auto_title = toml::from_str::<Settings>("auto_title = { kind = 'date' }")
        .unwrap()
        .auto_title;
    let before = Local::now().format("%d-%m-%Y").to_string();
    let popup = EntryPopup::new_entry(&app.settings);
    let after = Local::now().format("%d-%m-%Y").to_string();
    assert!([before, after].contains(&popup.title_txt.lines()[0]));

    app.settings.auto_title = toml::from_str::<Settings>("auto_title = 'Active title'")
        .unwrap()
        .auto_title;
    let popup = EntryPopup::new_entry(&app.settings);
    assert_eq!(popup.title_txt.lines(), ["Active title"]);
}

#[tokio::test]
async fn new_entries_keep_auto_title_and_calendar_date_behavior() {
    let mut app = create_default_app();
    app.settings = toml::from_str("auto_title = 'Daily journal'\nshow_entry_time = false").unwrap();
    let mut popup = EntryPopup::new_entry(&app.settings);
    assert_eq!(popup.title_txt.lines(), ["Daily journal"]);
    popup.original_date = Some(
        Local
            .with_ymd_and_hms(2026, 10, 24, 17, 18, 19)
            .unwrap()
            .with_timezone(&Utc),
    );
    popup.date_txt = TextArea::new(vec!["23-10-2026".into()]);
    let EntryPopupInputReturn::AddEntry(id) = popup.handle_confirm(&mut app).await.unwrap() else {
        panic!("valid new entry was not added");
    };
    let entry = app.get_entry(id).unwrap();
    assert_eq!(entry.title, "Daily journal");
    assert_eq!(
        entry.date,
        Local
            .with_ymd_and_hms(2026, 10, 23, 0, 0, 0)
            .unwrap()
            .with_timezone(&Utc)
    );
}

#[tokio::test]
async fn new_entry_keeps_creation_time_through_snapshot_retry_and_reload() {
    let mut app = create_default_app();
    let before = Utc::now();
    let mut popup = EntryPopup::new_entry(&app.settings);
    let after = Utc::now();
    let timestamp = popup.original_date.unwrap();
    assert!((before..=after).contains(&timestamp));
    assert_eq!(popup.title_txt.lines(), [""]);
    popup.title_txt = TextArea::new(vec!["Timed entry".into()]);
    let mut popup = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
    app.data_provide.set_return_err(true);
    assert!(popup.handle_confirm(&mut app).await.is_err());
    app.data_provide.set_return_err(false);
    let EntryPopupInputReturn::AddEntry(id) = popup.handle_confirm(&mut app).await.unwrap() else {
        panic!("valid new entry was not added");
    };
    assert_eq!(app.get_entry(id).unwrap().date, timestamp);
    app.load_entries().await.unwrap();
    assert_eq!(app.get_entry(id).unwrap().date, timestamp);
}

#[tokio::test]
async fn metadata_dialog_uses_local_calendar_day_without_changing_timestamp() {
    let mut app = create_default_app();
    app.settings.show_entry_time = false;
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    for hour in [0, 23] {
        let local = Local.with_ymd_and_hms(2026, 10, 30, hour, 9, 47).unwrap();
        let timestamp = local.with_timezone(&Utc);
        app.update_current_entry_attributes("Entry".into(), timestamp, vec![], None, None)
            .await
            .unwrap();
        let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
        assert_eq!(popup.date_txt.lines(), ["30-10-2026"]);
        popup.title_txt = TextArea::new(vec!["Edited".into()]);
        popup.handle_confirm(&mut app).await.unwrap();
        assert_eq!(app.get_current_entry().unwrap().date, timestamp);
    }
}

#[tokio::test]
async fn calendar_date_can_be_replaced_for_timestamps_at_legacy_limits() {
    let mut app = create_default_app();
    app.settings.show_entry_time = false;
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    for timestamp in [DateTime::<Utc>::MIN_UTC, DateTime::<Utc>::MAX_UTC] {
        app.update_current_entry_attributes("Imported entry".into(), timestamp, vec![], None, None)
            .await
            .unwrap();
        let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
        popup.date_txt = TextArea::new(vec!["30-10-2026".into()]);
        assert_eq!(
            popup.handle_confirm(&mut app).await.unwrap(),
            EntryPopupInputReturn::UpdateCurrentEntry
        );
        assert_eq!(
            app.get_current_entry().unwrap().date,
            Local
                .with_ymd_and_hms(2026, 10, 30, 0, 0, 0)
                .unwrap()
                .with_timezone(&Utc)
        );
    }
}

#[test]
fn encrypted_draft_snapshot_preserves_partial_form_and_tag_picker_without_history() {
    let mut popup = EntryPopup::from_entry(
        &Entry::new(
            7,
            Utc::now(),
            "Original".into(),
            "Body".into(),
            vec!["private tag".into()],
            Some(3),
        ),
        &Settings::default(),
    );
    popup.title_txt = TextArea::new(vec!["Unsaved private title".into()]);
    popup.title_txt.move_cursor(CursorMove::Jump(0, 6));
    popup.title_txt.set_yank_text("private clipboard history");
    popup.date_txt = TextArea::new(vec!["24-1".into()]);
    popup.priority_txt = TextArea::new(vec!["invalid priority".into()]);
    popup.tags_txt = TextArea::new(vec!["private tag, new tag".into()]);
    popup.active_txt = ActiveText::Tags;
    popup.tags_popup = Some(TagsPopup::new(
        "private tag, new tag",
        vec!["private tag".into(), "other tag".into()],
    ));
    popup
        .tags_popup
        .as_mut()
        .unwrap()
        .handle_input(&Input::new(KeyCode::Char(' '), KeyModifiers::NONE));
    popup
        .tags_popup
        .as_mut()
        .unwrap()
        .handle_input(&Input::new(KeyCode::Down, KeyModifiers::NONE));
    popup.validate_all();
    assert!(!popup.is_input_valid());
    let snapshot = popup.snapshot().unwrap();
    assert!(!snapshot.contains("private clipboard history"));
    let mut restored = EntryPopup::from_snapshot(&snapshot).unwrap();
    assert_eq!(restored.snapshot().unwrap(), snapshot);
    assert_eq!(restored.original_date, popup.original_date);
    assert!(!restored.is_input_valid());
    assert_eq!(restored.date_err_msg, popup.date_err_msg);
    assert_eq!(restored.priority_err_msg, popup.priority_err_msg);
    assert_eq!(restored.title_txt.yank_text(), "");
    assert!(!restored.title_txt.undo());
    restored.handle_tags_popup_input(&Input::new(KeyCode::Enter, KeyModifiers::NONE));
    popup.handle_tags_popup_input(&Input::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(restored.tags_txt.lines(), popup.tags_txt.lines());
}

#[tokio::test]
async fn restored_new_entry_form_keeps_auto_title_and_can_be_saved() {
    let mut app = create_default_app();
    app.settings.auto_title = toml::from_str::<Settings>("auto_title = 'Daily journal'")
        .unwrap()
        .auto_title;
    let popup = EntryPopup::new_entry(&app.settings);
    let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
    assert_eq!(restored.title_txt.lines(), ["Daily journal"]);
    assert!(!restored.is_edit_entry);
    assert!(matches!(
        restored.handle_confirm(&mut app).await.unwrap(),
        EntryPopupInputReturn::AddEntry(_)
    ));
}

#[test]
fn malformed_form_snapshots_fail_without_exposing_their_private_values() {
    let error = match EntryPopup::from_snapshot(r#"{"private":"secret tag"}"#) {
        std::result::Result::Ok(_) => panic!("accepted invalid snapshot"),
        Err(error) => error,
    };
    assert_eq!(error.to_string(), "Invalid entry form snapshot");
    let popup = EntryPopup::new_entry(&Settings::default());
    let snapshot = popup
        .snapshot()
        .unwrap()
        .replacen("\"version\":1", "\"version\":999", 1);
    assert!(EntryPopup::from_snapshot(&snapshot).is_err());
}

#[tokio::test]
async fn hidden_priority_is_not_rendered_or_focused_in_new_and_edit_dialogs() {
    use ratatui::{Terminal, backend::TestBackend};

    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    app.settings.show_entry_priority = false;
    for mut popup in [
        EntryPopup::new_entry(&app.settings),
        EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings),
    ] {
        let priority = popup.priority_txt.lines().to_vec();
        for code in [KeyCode::Tab, KeyCode::Down, KeyCode::Tab] {
            popup
                .handle_input(&Input::new(code, KeyModifiers::NONE), &mut app)
                .await
                .unwrap();
        }
        if popup.show_prompt {
            popup
                .handle_input(&Input::new(KeyCode::Tab, KeyModifiers::NONE), &mut app)
                .await
                .unwrap();
        }
        assert_eq!(popup.active_txt, ActiveText::Tags);
        popup
            .handle_input(
                &Input::new(KeyCode::Char('z'), KeyModifiers::NONE),
                &mut app,
            )
            .await
            .unwrap();
        assert!(popup.tags_txt.lines()[0].ends_with('z'));
        assert_eq!(popup.priority_txt.lines(), priority);
        popup
            .handle_input(&Input::new(KeyCode::Up, KeyModifiers::NONE), &mut app)
            .await
            .unwrap();
        assert_eq!(popup.active_txt, ActiveText::Date);
        for size in [(100, 30), (60, 26)] {
            let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).unwrap();
            terminal
                .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
                .unwrap();
            let text: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(text.contains("Title"));
            assert!(text.contains("Date"));
            assert!(text.contains("Tags"));
            assert!(!text.contains("Priority"));
        }
    }
    app.settings.show_entry_priority = true;
    let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
    for _ in 0..3 {
        popup
            .handle_input(&Input::new(KeyCode::Tab, KeyModifiers::NONE), &mut app)
            .await
            .unwrap();
    }
    assert_eq!(popup.active_txt, ActiveText::Priority);
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
        .unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.contains("Priority"));
}

#[tokio::test]
async fn hidden_priority_survives_metadata_edits_and_encrypted_form_restoration() {
    for priority in [None, Some(0), Some(37), Some(u32::MAX)] {
        let mut app = create_default_app();
        app.load_entries().await.unwrap();
        app.current_entry_id = Some(1);
        let original = app.get_current_entry().unwrap().clone();
        app.update_current_entry_attributes(
            original.title.clone(),
            original.date,
            original.tags.clone(),
            priority,
            None,
        )
        .await
        .unwrap();
        app.settings.show_entry_priority = false;
        let mut popup = EntryPopup::from_entry(app.get_current_entry().unwrap(), &app.settings);
        popup.title_txt = TextArea::new(vec!["Renamed entry".into()]);
        popup.tags_txt = TextArea::new(vec!["updated tag".into()]);
        let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
        assert!(!restored.show_priority);
        assert_eq!(
            restored.handle_confirm(&mut app).await.unwrap(),
            EntryPopupInputReturn::UpdateCurrentEntry
        );
        app.load_entries().await.unwrap();
        let saved = app.get_current_entry().unwrap();
        assert_eq!(saved.priority, priority);
        assert_eq!(saved.title, "Renamed entry");
        assert_eq!(saved.tags, ["updated tag"]);
        assert_eq!(saved.date, original.date);
        assert_eq!(saved.content, original.content);
    }
}

#[tokio::test]
async fn hidden_priority_keeps_new_entry_defaults_and_auto_title() {
    for priority in [None, Some(0), Some(5)] {
        let mut app = create_default_app();
        app.settings =
            toml::from_str("show_entry_priority = false\nauto_title = 'Daily journal'").unwrap();
        app.settings.default_journal_priority = priority;
        let popup = EntryPopup::new_entry(&app.settings);
        let mut popup = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
        assert!(!popup.show_priority);
        let EntryPopupInputReturn::AddEntry(id) = popup.handle_confirm(&mut app).await.unwrap()
        else {
            panic!("valid new entry was not added");
        };
        app.load_entries().await.unwrap();
        let saved = app.get_entry(id).unwrap();
        assert_eq!(saved.title, "Daily journal");
        assert_eq!(saved.priority, priority);
    }
}

#[tokio::test]
async fn prompt_choice_defaults_yes_and_survives_failed_save_snapshot_and_undo() {
    for include_prompt in [false, true] {
        let mut app = create_default_app();
        app.settings.auto_title = toml::from_str::<Settings>("auto_title = 'Daily'")
            .unwrap()
            .auto_title;
        let mut popup = EntryPopup::new_entry(&app.settings);
        assert!(popup.include_prompt);
        assert!(popup.prompt_focus_yes);
        assert_eq!(popup.title_txt.lines(), ["Daily"]);
        for code in [
            KeyCode::Tab,
            KeyCode::Char(' '),
            KeyCode::Tab,
            KeyCode::Right,
            KeyCode::Char(' '),
            KeyCode::Char(' '),
        ] {
            popup
                .handle_input(&Input::new(code, KeyModifiers::NONE), &mut app)
                .await
                .unwrap();
        }
        assert_eq!(popup.active_txt, ActiveText::Prompt);
        assert_eq!(popup.mood, Some(Mood::Low));
        assert!(!popup.include_prompt);
        if include_prompt {
            for code in [KeyCode::Left, KeyCode::Char(' ')] {
                popup
                    .handle_input(&Input::new(code, KeyModifiers::NONE), &mut app)
                    .await
                    .unwrap();
            }
        }
        let mut restored = EntryPopup::from_snapshot(&popup.snapshot().unwrap()).unwrap();
        assert_eq!(restored.include_prompt, include_prompt);
        assert_eq!(restored.prompt_focus_yes, include_prompt);
        assert_eq!(restored.active_txt, ActiveText::Prompt);
        app.data_provide.set_return_err(true);
        assert!(restored.handle_confirm(&mut app).await.is_err());
        assert_eq!(restored.include_prompt, include_prompt);
        assert!(app.history.pop_undo().is_none());
        app.data_provide.set_return_err(false);
        let EntryPopupInputReturn::AddEntry(id) = restored.handle_confirm(&mut app).await.unwrap()
        else {
            panic!("Entry was not created");
        };
        let saved = app.get_entry(id).unwrap().clone();
        assert_eq!(saved.title, "Daily");
        assert_eq!(saved.mood, Some(Mood::Low));
        assert_eq!(saved.journal_prompt.is_some(), include_prompt);
        app.undo().await.unwrap();
        app.redo().await.unwrap();
        app.load_entries().await.unwrap();
        assert_eq!(app.get_entry(id), Some(&saved));
        assert!(EntryPopup::new_entry(&app.settings).include_prompt);
    }
}

#[tokio::test]
async fn prompt_choice_is_only_offered_for_new_entries_with_mood_and_prompts_enabled() {
    for mood in [false, true] {
        for prompts in [false, true] {
            let mut app = create_default_app();
            app.load_entries().await.unwrap();
            app.settings.show_entry_mood = mood;
            app.settings.journal_prompts = prompts;
            for mut popup in [
                EntryPopup::new_entry(&app.settings),
                EntryPopup::from_entry(&app.entries[0], &app.settings),
            ] {
                let visible = mood && prompts && !popup.is_edit_entry;
                assert_eq!(popup.show_prompt, visible);
                let mut visited_prompt = false;
                for _ in 0..6 {
                    popup
                        .handle_input(&Input::new(KeyCode::Tab, KeyModifiers::NONE), &mut app)
                        .await
                        .unwrap();
                    visited_prompt |= popup.active_txt == ActiveText::Prompt;
                }
                assert_eq!(visited_prompt, visible);
                let mut terminal =
                    ratatui::Terminal::new(ratatui::backend::TestBackend::new(240, 40)).unwrap();
                terminal
                    .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
                    .unwrap();
                let text: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                assert_eq!(text.contains("Would you like a journal prompt?"), visible);
            }
        }
    }
}

#[test]
fn mood_and_prompt_questions_share_a_row_with_choices_centred_in_each_half() {
    let mut popup = EntryPopup::new_entry(&Settings::default());
    popup.active_txt = ActiveText::Prompt;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(240, 40)).unwrap();
    terminal
        .draw(|frame| popup.render_widget(frame, frame.area(), &Styles::default()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let lines: Vec<String> = buffer
        .content
        .chunks(240)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect())
        .collect();
    let locate = |text: &str| {
        lines
            .iter()
            .enumerate()
            .find_map(|(y, row)| row.find(text).map(|x| (row[..x].chars().count(), y)))
            .unwrap()
    };
    let mood = "How is your mood at the moment?";
    let prompt = "Would you like a journal prompt?";
    let choices = "[ ] Low [ ] Average [ ] High";
    let answers = "[x] Yes [ ] No";
    let (mx, my) = locate(mood);
    let (px, py) = locate(prompt);
    let (cx, cy) = locate(choices);
    let (ax, ay) = locate(answers);
    assert_eq!(my, py);
    assert_eq!(cy, ay);
    assert_eq!(cy, my + 2);
    assert!(px > mx + mood.len());
    assert!((2 * mx + mood.len()).abs_diff(2 * cx + choices.len()) <= 1);
    assert!((2 * px + prompt.len()).abs_diff(2 * ax + answers.len()) <= 1);
    let (sx, sy) = locate("Press Space");
    assert_eq!(
        buffer[(sx as u16 + 6, sy as u16)].fg,
        menu_key_style().fg.unwrap()
    );
}

#[test]
fn older_entry_snapshots_keep_the_default_prompt_choice() {
    let popup = EntryPopup::new_entry(&Settings::default());
    let mut snapshot: serde_json::Value = serde_json::from_str(&popup.snapshot().unwrap()).unwrap();
    for field in ["show_prompt", "include_prompt", "prompt_focus_yes"] {
        snapshot.as_object_mut().unwrap().remove(field);
    }
    let restored = EntryPopup::from_snapshot(&snapshot.to_string()).unwrap();
    assert!(restored.include_prompt);
    assert!(restored.prompt_focus_yes);
    assert!(!restored.show_prompt);
}
