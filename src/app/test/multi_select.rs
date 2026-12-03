use super::*;
use ui::{MsgBoxResult, Styles, UICommand};

#[tokio::test]
async fn partial_bulk_delete_keeps_only_remaining_entries_selected_and_can_retry() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    let original = app.entries.clone();
    app.selected_entries
        .extend(original.iter().map(|entry| entry.id));
    app.data_provide.deletes_before_error = Some(1);
    let mut ui = UIComponents::new(Styles::default());
    UICommand::EnterMultiSelectMode
        .execute(&mut ui, &mut app)
        .await
        .unwrap();

    let result = UICommand::MulSelDeleteEntries
        .continue_executing(&mut ui, &mut app, MsgBoxResult::Yes)
        .await;

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Test delete error")
    );
    assert_eq!(app.entries.len(), original.len() - 1);
    let remaining: HashSet<u32> = app.entries.iter().map(|entry| entry.id).collect();
    assert_eq!(app.selected_entries, remaining);
    let stored = app.data_provide.load_all_entries().await.unwrap();
    assert_eq!(stored.len(), app.entries.len());
    assert!(
        stored
            .iter()
            .all(|entry| app.get_entry(entry.id) == Some(entry))
    );

    app.data_provide.deletes_before_error = None;
    UICommand::MulSelDeleteEntries
        .continue_executing(&mut ui, &mut app, MsgBoxResult::Yes)
        .await
        .unwrap();

    assert!(app.entries.is_empty());
    assert!(app.selected_entries.is_empty());
    assert!(
        app.data_provide
            .load_all_entries()
            .await
            .unwrap()
            .is_empty()
    );

    for _ in &original {
        app.undo().await.unwrap().unwrap();
    }
    assert_eq!(app.entries.len(), original.len());
    for entry in &original {
        assert_eq!(app.get_entry(entry.id), Some(entry));
    }
    assert!(app.undo().await.unwrap().is_none());

    for _ in &original {
        app.redo().await.unwrap();
    }
    assert!(app.entries.is_empty());
    assert!(
        app.data_provide
            .load_all_entries()
            .await
            .unwrap()
            .is_empty()
    );
}
