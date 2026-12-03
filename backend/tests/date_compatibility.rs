#![cfg(any(
    feature = "json",
    feature = "sqlite",
    feature = "file",
    feature = "vjournal"
))]

use backend::{DataProvider, EncryptedNote, Entry, EntryDraft};

async fn protected_dates_round_trip(mut provider: impl DataProvider) {
    for text in [
        "1970-01-01T00:00:00Z",
        "2024-02-29T12:34:56.120Z",
        "2024-02-29T12:34:56.123400Z",
        "2024-02-29T12:34:56.123456789Z",
        "2016-12-31T23:59:60.123Z",
        "+10000-01-01T00:00:00Z",
        "-262143-01-01T00:00:00Z",
        "+262142-12-31T23:59:59.999999999Z",
    ] {
        let entry = Entry::from_draft(
            0,
            EntryDraft::new(text.parse().unwrap(), "Legacy date".into(), vec![], None),
        )
        .with_protection(EncryptedNote {
            version: 1,
            identity: backend::protection::new_note_identity(),
            // Storage validation only; decryption fixtures are tested separately.
            ciphertext:
                "-----BEGIN AGE ENCRYPTED FILE-----\ndGVzdA==\n-----END AGE ENCRYPTED FILE-----\n"
                    .into(),
        });
        let mut stored = provider
            .add_entry(EntryDraft::from_entry(entry))
            .await
            .unwrap();
        assert_eq!(serde_json::to_value(&stored).unwrap()["date"], text);
        stored.title = "Changed title".into();
        provider.update_entry(stored.clone()).await.unwrap();
        let loaded = provider.load_all_entries().await.unwrap();
        let restored = loaded.iter().find(|entry| entry.id == stored.id).unwrap();
        assert_eq!(restored, &stored);
        assert_eq!(serde_json::to_value(restored).unwrap()["date"], text);
        let exported = provider.get_export_object(&[stored.id]).await.unwrap();
        assert_eq!(
            serde_json::to_value(&exported.entries[0]).unwrap()["date"],
            text
        );
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn protected_json_dates_keep_legacy_precision_and_range() {
    let directory = tempfile::tempdir().unwrap();
    protected_dates_round_trip(backend::JsonDataProvide::new(
        directory.path().join("entries.json"),
    ))
    .await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn protected_sqlite_dates_keep_legacy_precision_and_range() {
    protected_dates_round_trip(
        backend::SqliteDataProvide::create("sqlite::memory:")
            .await
            .unwrap(),
    )
    .await;
}

#[cfg(feature = "file")]
#[tokio::test]
async fn protected_file_dates_keep_legacy_precision_and_range() {
    let directory = tempfile::tempdir().unwrap();
    protected_dates_round_trip(backend::FileDataProvider::new(
        directory.path().to_owned(),
        backend::FileFormat::Plain,
    ))
    .await;
}

#[cfg(feature = "vjournal")]
#[tokio::test]
async fn protected_vjournal_dates_keep_legacy_precision_and_range() {
    let directory = tempfile::tempdir().unwrap();
    protected_dates_round_trip(backend::VjournalDataProvide::new(
        directory.path().to_owned(),
    ))
    .await;
}
