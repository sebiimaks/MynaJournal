use super::*;

#[cfg(any(feature = "json", feature = "sqlite"))]
#[tokio::test]
async fn redo_never_edits_or_deletes_a_replacement_entry() {
    use backend::journal::{JournalBackend, JournalProvider};

    for action in ["content", "attributes", "deletion", "creation"] {
        let dir = tempfile::tempdir().unwrap();
        for backend in [
            #[cfg(feature = "json")]
            JournalBackend::Json(dir.path().join("entries.json")),
            #[cfg(feature = "sqlite")]
            JournalBackend::Sqlite(dir.path().join("entries.db")),
        ] {
            let provider = JournalProvider::open(backend.clone()).await.unwrap();
            let mut app = App::new(provider, Settings::default());
            app.load_entries().await.unwrap();
            let old = app
                .add_entry("Alpha".into(), Utc::now(), vec![], None, None, false)
                .await
                .unwrap();
            app.current_entry_id = Some(old);
            match action {
                "content" => app
                    .update_current_entry_content("Alpha body".into())
                    .await
                    .unwrap(),
                "attributes" => app
                    .update_current_entry_attributes(
                        "Edited Alpha".into(),
                        Utc::now(),
                        vec!["old".into()],
                        Some(3),
                        None,
                    )
                    .await
                    .unwrap(),
                "deletion" => app.delete_entry(old).await.unwrap(),
                "creation" => {}
                _ => unreachable!(),
            }
            app.undo().await.unwrap();
            if action != "creation" {
                app.delete_entry(old).await.unwrap();
            }
            let new = app
                .add_entry("Beta".into(), Utc::now(), vec![], None, None, false)
                .await
                .unwrap();
            app.current_entry_id = Some(new);
            app.update_current_entry_content("Beta body".into())
                .await
                .unwrap();
            let beta = app.get_entry(new).unwrap().clone();
            let restored = app.redo().await.unwrap();
            assert_eq!(app.get_entry(new), Some(&beta), "{backend:?} {action}");
            assert_ne!(old, new, "{backend:?} {action}");
            if action == "creation" {
                assert_eq!(restored, Some(old));
                assert_eq!(app.get_entry(old).unwrap().title, "Alpha");
            } else {
                assert_eq!(restored, None);
                assert!(app.get_entry(old).is_none());
            }
            drop(app);
            let mut reopened = JournalProvider::open(backend).await.unwrap();
            let stored = reopened.load_all_entries().await.unwrap();
            assert!(stored.contains(&beta));
            assert_eq!(stored.len(), if action == "creation" { 2 } else { 1 });
        }
    }
}

#[tokio::test]
async fn a_fresh_edit_supersedes_redo_of_an_undone_deletion() {
    for edit_body in [true, false] {
        let mut app = create_default_app();
        app.load_entries().await.unwrap();
        app.delete_entry(1).await.unwrap();
        app.current_entry_id = app.undo().await.unwrap();
        if edit_body {
            app.update_current_entry_content("Keep this edit".into())
                .await
                .unwrap();
        } else {
            app.update_current_entry_attributes("New title".into(), Utc::now(), vec![], None, None)
                .await
                .unwrap();
        }
        let edited = app.get_entry(1).unwrap().clone();
        app.redo().await.unwrap();
        assert_eq!(app.get_entry(1), Some(&edited));
        assert_eq!(app.undo().await.unwrap(), Some(1));
        assert_eq!(app.redo().await.unwrap(), Some(1));
        assert_eq!(app.get_entry(1), Some(&edited));
    }
}

#[tokio::test]
async fn deleting_an_entry_only_discards_its_redo_after_success() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    for id in [0, 1] {
        app.current_entry_id = Some(id);
        app.update_current_entry_content(format!("Edit {id}"))
            .await
            .unwrap();
        app.undo().await.unwrap();
    }
    app.data_provide.set_return_err(true);
    assert!(app.delete_entry(1).await.is_err());
    app.data_provide.set_return_err(false);
    assert_eq!(app.redo().await.unwrap(), Some(1));
    app.undo().await.unwrap();
    app.delete_entry(1).await.unwrap();
    assert_eq!(app.redo().await.unwrap(), Some(0));
    assert_eq!(app.get_entry(0).unwrap().content, "Edit 0");
    assert_eq!(app.redo().await.unwrap(), None);
    assert_eq!(app.undo().await.unwrap(), Some(0));
    assert_eq!(app.undo().await.unwrap(), Some(1));
}

#[tokio::test]
/// Test for adding Entry
async fn add() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();

    let original_count = app.get_active_entries().count();

    let added_title = "Added";

    let id = app
        .add_entry(
            added_title.into(),
            DateTime::default(),
            vec![],
            None,
            None,
            true,
        )
        .await
        .unwrap();

    assert!(app.get_entry(id).is_some());

    app.undo().await.unwrap();

    assert_eq!(app.get_active_entries().count(), original_count);
    assert!(app.get_entry(id).is_none());

    let _id = app.redo().await.unwrap().unwrap();

    assert_eq!(app.get_active_entries().count(), original_count + 1);
    assert!(
        app.get_entry(id)
            .is_some_and(|entry| entry.title == added_title)
    )
}

#[tokio::test]
/// Test for removing Entry
async fn remove() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();

    let original_count = app.get_active_entries().count();
    let id = 1;
    let title = app.get_entry(id).unwrap().title.to_owned();

    app.delete_entry(id).await.unwrap();

    assert!(app.get_active_entries().all(|e| e.title != title));
    assert_eq!(app.get_active_entries().count(), original_count - 1);

    let _id = app.undo().await.unwrap().unwrap();

    assert!(app.get_active_entries().any(|e| e.title == title));
    assert_eq!(app.get_active_entries().count(), original_count);

    app.redo().await.unwrap();

    assert!(app.get_active_entries().all(|e| e.title != title));
    assert_eq!(app.get_active_entries().count(), original_count - 1);
}

#[tokio::test]
/// Test for Updating entry attributes
async fn update_attributes() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();

    app.current_entry_id = Some(1);

    let current = app.get_current_entry().unwrap();

    let id = current.id;
    let original_title = current.title.to_owned();
    let changed_title = "Changed_Title";

    app.update_current_entry_attributes(
        changed_title.into(),
        current.date,
        current.tags.to_owned(),
        current.priority,
        None,
    )
    .await
    .unwrap();

    let update_entry = app.get_entry(id).unwrap();
    assert_eq!(&update_entry.title, changed_title);

    let _id = app.undo().await.unwrap().unwrap();

    let undo_entry = app.get_entry(id).unwrap();
    assert_eq!(undo_entry.title, original_title);

    let _id = app.redo().await.unwrap().unwrap();
    let redo_entry = app.get_entry(id).unwrap();
    assert_eq!(redo_entry.title, changed_title);
}

#[tokio::test]
/// Test for Updating Entry Content
async fn update_content() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();

    app.current_entry_id = Some(1);

    let current = app.get_current_entry().unwrap();

    let id = current.id;
    let original_content = current.content.to_owned();
    let changed_content = "Changed_content";

    app.update_current_entry_content(changed_content.into())
        .await
        .unwrap();

    let update_entry = app.get_entry(id).unwrap();
    assert_eq!(&update_entry.content, changed_content);

    let _id = app.undo().await.unwrap().unwrap();

    let undo_entry = app.get_entry(id).unwrap();
    assert_eq!(undo_entry.content, original_content);

    let _id = app.redo().await.unwrap().unwrap();
    let redo_entry = app.get_entry(id).unwrap();
    assert_eq!(redo_entry.content, changed_content);
}

#[tokio::test]
async fn undo_redo_after_restoring_deleted_entry_keeps_history_id() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();

    let a_id = app
        .add_entry("A".into(), DateTime::default(), vec![], None, None, true)
        .await
        .unwrap();
    let _b_id = app
        .add_entry("B".into(), DateTime::default(), vec![], None, None, true)
        .await
        .unwrap();

    app.current_entry_id = Some(a_id);
    app.update_current_entry_content("edited content".into())
        .await
        .unwrap();
    app.delete_entry(a_id).await.unwrap();

    let restored_id = app.undo().await.unwrap().unwrap();
    assert_eq!(restored_id, a_id);

    app.undo().await.unwrap();
    assert_eq!(app.get_entry(a_id).unwrap().content, "");

    app.redo().await.unwrap();
    assert_eq!(app.get_entry(a_id).unwrap().content, "edited content");

    app.redo().await.unwrap();
    assert!(app.get_entry(a_id).is_none());
}

#[tokio::test]
/// This test will run multiple delete calls, undo do them, then redo them
async fn many() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();

    let original_count = app.get_active_entries().count();
    let mut current_count = original_count;

    while current_count > 0 {
        let id = app.entries.first().unwrap().id;
        app.delete_entry(id).await.unwrap();
        current_count -= 1;
        assert_eq!(app.entries.len(), current_count);
    }

    for _ in 0..original_count {
        app.undo().await.unwrap();
        current_count += 1;
        assert_eq!(app.entries.len(), current_count);
    }

    for _ in 0..original_count {
        app.redo().await.unwrap();
        current_count -= 1;
        assert_eq!(app.entries.len(), current_count);
    }
}

#[tokio::test]
async fn failed_undo_and_redo_of_content_can_be_retried() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let original = app.get_current_entry().unwrap().content.clone();
    app.update_current_entry_content("Changed".into())
        .await
        .unwrap();

    app.data_provide.set_return_err(true);
    assert!(app.undo().await.is_err());
    assert_eq!(app.get_current_entry().unwrap().content, "Changed");
    app.data_provide.set_return_err(false);
    assert_eq!(app.undo().await.unwrap(), Some(1));
    assert_eq!(app.get_current_entry().unwrap().content, original);
    assert!(app.undo().await.unwrap().is_none());

    app.data_provide.set_return_err(true);
    assert!(app.redo().await.is_err());
    assert_eq!(app.get_current_entry().unwrap().content, original);
    app.data_provide.set_return_err(false);
    assert_eq!(app.redo().await.unwrap(), Some(1));
    assert_eq!(app.get_current_entry().unwrap().content, "Changed");
    assert!(app.redo().await.unwrap().is_none());
}

#[tokio::test]
async fn failed_history_restore_keeps_metadata_until_retry_succeeds() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    let original = app.get_entry(1).unwrap().clone();
    app.delete_entry(1).await.unwrap();

    app.data_provide.set_return_err(true);
    assert!(app.undo().await.is_err());
    assert!(app.get_entry(1).is_none());
    assert!(app.data_provide.restore_metadata.contains(&1));

    app.data_provide.set_return_err(false);
    assert_eq!(app.undo().await.unwrap(), Some(1));
    assert_eq!(app.get_entry(1), Some(&original));
    assert!(app.data_provide.restored_with_metadata);
    assert!(app.data_provide.restore_metadata.is_empty());

    app.data_provide.set_return_err(true);
    assert!(app.redo().await.is_err());
    assert_eq!(app.get_entry(1), Some(&original));
    app.data_provide.set_return_err(false);
    app.redo().await.unwrap();
    assert!(app.get_entry(1).is_none());
    assert!(app.data_provide.restore_metadata.contains(&1));
}

#[tokio::test]
async fn redo_restore_metadata_survives_new_undo_history() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    let id = app
        .add_entry(
            "New entry".into(),
            DateTime::default(),
            vec![],
            None,
            None,
            true,
        )
        .await
        .unwrap();
    app.undo().await.unwrap();
    app.update_current_entry_content("Changed".into())
        .await
        .unwrap();
    assert!(app.data_provide.restore_metadata.contains(&id));

    app.data_provide.set_return_err(true);
    assert!(app.redo().await.is_err());
    assert!(app.data_provide.restore_metadata.contains(&id));
    app.data_provide.set_return_err(false);
    assert_eq!(app.redo().await.unwrap(), Some(id));
    assert!(app.data_provide.restored_with_metadata);
}

#[tokio::test]
async fn history_eviction_releases_deleted_entry_metadata() {
    for operation in ["add", "attributes", "content", "remove"] {
        let mut app = create_default_app();
        app.history = HistoryManager::new(1);
        app.load_entries().await.unwrap();
        app.current_entry_id = Some(1);
        app.delete_entry(0).await.unwrap();
        assert!(app.data_provide.restore_metadata.contains(&0));

        match operation {
            "add" => {
                app.add_entry("New".into(), DateTime::default(), vec![], None, None, true)
                    .await
                    .unwrap();
            }
            "attributes" => {
                app.update_current_entry_attributes(
                    "Changed".into(),
                    DateTime::default(),
                    vec![],
                    None,
                    None,
                )
                .await
                .unwrap();
            }
            "content" => {
                app.update_current_entry_content("Changed".into())
                    .await
                    .unwrap();
            }
            "remove" => app.delete_entry(1).await.unwrap(),
            _ => unreachable!(),
        }

        assert!(
            !app.data_provide.restore_metadata.contains(&0),
            "metadata retained after {operation} evicted its history"
        );
    }
}

#[tokio::test]
async fn disabled_history_releases_deleted_entry_metadata_immediately() {
    let mut app = create_default_app();
    app.history = HistoryManager::new(0);
    app.load_entries().await.unwrap();
    app.delete_entry(0).await.unwrap();
    assert!(app.data_provide.restore_metadata.is_empty());
    assert!(app.undo().await.unwrap().is_none());
}

#[tokio::test]
async fn reloading_external_changes_discards_attribute_and_content_history() {
    for change_attributes in [false, true] {
        for redo in [false, true] {
            let mut app = create_default_app();
            app.load_entries().await.unwrap();
            app.current_entry_id = Some(1);
            let original = app.get_entry(1).unwrap().clone();
            if change_attributes {
                app.update_current_entry_attributes(
                    "Edited title".into(),
                    original.date,
                    original.tags.clone(),
                    original.priority,
                    None,
                )
                .await
                .unwrap();
            } else {
                app.update_current_entry_content("Edited content".into())
                    .await
                    .unwrap();
            }
            if redo {
                app.undo().await.unwrap();
            }
            let mut replacement = app.get_entry(1).unwrap().clone();
            replacement.title = "Externally replaced title".into();
            replacement.content = "Externally replaced content".into();
            app.data_provide
                .update_entry(replacement.clone())
                .await
                .unwrap();
            app.load_entries().await.unwrap();

            assert_eq!(app.undo().await.unwrap(), None);
            assert_eq!(app.redo().await.unwrap(), None);
            assert_eq!(app.get_entry(1), Some(&replacement));
            assert!(
                app.data_provide
                    .load_all_entries()
                    .await
                    .unwrap()
                    .contains(&replacement)
            );
        }
    }
}

#[tokio::test]
async fn reloading_replacement_with_same_id_prevents_undo_from_deleting_it() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    let id = app
        .add_entry(
            "Created locally".into(),
            DateTime::default(),
            vec![],
            None,
            None,
            true,
        )
        .await
        .unwrap();
    let mut replacement = app.get_entry(id).unwrap().clone();
    replacement.title = "Externally replaced entry".into();
    replacement.content = "Content created after the original entry".into();
    app.data_provide.remove_entry(id).await.unwrap();
    app.data_provide
        .restore_entry(replacement.clone())
        .await
        .unwrap();

    app.load_entries().await.unwrap();

    assert_eq!(app.undo().await.unwrap(), None);
    assert_eq!(app.redo().await.unwrap(), None);
    assert_eq!(app.get_entry(id), Some(&replacement));
    assert!(
        app.data_provide
            .load_all_entries()
            .await
            .unwrap()
            .contains(&replacement)
    );
}

#[tokio::test]
async fn reloading_external_deletion_discards_creation_history_without_panicking() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    let original = app.entries.clone();
    let id = app
        .add_entry(
            "Created locally".into(),
            DateTime::default(),
            vec![],
            None,
            None,
            true,
        )
        .await
        .unwrap();
    app.data_provide.remove_entry(id).await.unwrap();

    app.load_entries().await.unwrap();

    assert_eq!(app.undo().await.unwrap(), None);
    assert_eq!(app.redo().await.unwrap(), None);
    assert_eq!(app.entries, original);
    assert!(app.data_provide.restore_metadata.is_empty());
}

#[tokio::test]
async fn successful_reload_discards_both_history_stacks_and_restore_metadata() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.current_entry_id = Some(1);
    app.update_current_entry_content("Local edit".into())
        .await
        .unwrap();
    let id = app
        .add_entry(
            "Created locally".into(),
            DateTime::default(),
            vec![],
            None,
            None,
            true,
        )
        .await
        .unwrap();
    app.undo().await.unwrap();
    assert!(app.data_provide.restore_metadata.contains(&id));
    let before_reload = app.entries.clone();
    app.selected_entries
        .extend(before_reload.iter().map(|entry| entry.id));

    app.load_entries().await.unwrap();

    assert_eq!(app.undo().await.unwrap(), None);
    assert_eq!(app.redo().await.unwrap(), None);
    assert_eq!(app.entries, before_reload);
    assert!(app.get_entry(id).is_none());
    assert!(app.data_provide.restore_metadata.is_empty());
    assert!(app.selected_entries.is_empty());
}

#[tokio::test]
async fn reloading_unchanged_entries_discards_creation_history() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    let id = app
        .add_entry(
            "Created locally".into(),
            DateTime::default(),
            vec![],
            None,
            None,
            true,
        )
        .await
        .unwrap();
    let before_reload = app.entries.clone();

    app.load_entries().await.unwrap();

    assert_eq!(app.undo().await.unwrap(), None);
    assert_eq!(app.redo().await.unwrap(), None);
    assert_eq!(app.entries, before_reload);
    assert_eq!(app.get_entry(id).unwrap().title, "Created locally");
}

#[tokio::test]
async fn failed_reload_preserves_history_and_restore_metadata() {
    for redo in [false, true] {
        let mut app = create_default_app();
        app.load_entries().await.unwrap();
        let entry = if redo {
            let id = app
                .add_entry(
                    "Created locally".into(),
                    DateTime::default(),
                    vec![],
                    None,
                    None,
                    true,
                )
                .await
                .unwrap();
            let entry = app.get_entry(id).unwrap().clone();
            app.undo().await.unwrap();
            entry
        } else {
            let entry = app.get_entry(1).unwrap().clone();
            app.delete_entry(entry.id).await.unwrap();
            entry
        };
        let before_reload = app.entries.clone();
        app.selected_entries
            .extend(before_reload.iter().map(|entry| entry.id));
        let selection = app.selected_entries.clone();
        assert!(app.data_provide.restore_metadata.contains(&entry.id));
        app.data_provide.set_return_err(true);

        assert!(app.load_entries().await.is_err());

        assert_eq!(app.entries, before_reload);
        assert_eq!(app.selected_entries, selection);
        assert!(app.data_provide.restore_metadata.contains(&entry.id));
        app.data_provide.set_return_err(false);
        let restored = if redo {
            app.redo().await
        } else {
            app.undo().await
        };
        assert_eq!(restored.unwrap(), Some(entry.id));
        assert_eq!(app.get_entry(entry.id), Some(&entry));
        assert!(app.data_provide.restored_with_metadata);
        assert!(app.data_provide.restore_metadata.is_empty());
    }
}

#[tokio::test]
async fn deleting_an_unloaded_entry_returns_an_error_without_changing_storage() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    let external = app
        .data_provide
        .add_entry(EntryDraft::new(
            DateTime::default(),
            "Not loaded in the app".into(),
            vec![],
            None,
        ))
        .await
        .unwrap();
    let stored = app.data_provide.load_all_entries().await.unwrap();

    let error = app.delete_entry(external.id).await.unwrap_err();

    assert!(error.to_string().contains("no longer loaded"));
    assert_eq!(app.data_provide.load_all_entries().await.unwrap(), stored);
    assert!(app.data_provide.restore_metadata.is_empty());
    assert_eq!(app.undo().await.unwrap(), None);
}

#[tokio::test]
async fn deleting_entries_updates_selection_only_after_successful_writes() {
    let mut app = create_default_app();
    app.load_entries().await.unwrap();
    app.selected_entries.extend([0, 1]);
    app.data_provide.set_return_err(true);

    assert!(app.delete_entry(0).await.is_err());
    assert_eq!(app.selected_entries, HashSet::from([0, 1]));
    assert!(app.get_entry(0).is_some());
    assert_eq!(app.undo().await.unwrap(), None);

    app.data_provide.set_return_err(false);
    app.delete_entry(0).await.unwrap();

    assert_eq!(app.selected_entries, HashSet::from([1]));
    assert!(app.get_entry(0).is_none());
    assert_eq!(app.undo().await.unwrap(), Some(0));
    assert!(app.get_entry(0).is_some());
}
