use super::pq_tests::{
    backends, canonical_records, legacy_provider, password, test_header, write_encrypted_store,
};
use super::*;

#[tokio::test]
#[ignore = "requires syscall fault injection; run scripts/test-journal-durability.py"]
async fn failed_stage_directory_flush_preserves_legacy_journals() {
    let fault = PathBuf::from(
        std::env::var_os("MYNA_JOURNAL_DURABILITY_FAULT")
            .expect("Run through scripts/test-journal-durability.py"),
    );
    let directory = tempfile::tempdir().unwrap();
    for backend in backends(directory.path())
        .into_iter()
        .filter(JournalBackend::directory)
    {
        let (mut provider, expected) = legacy_provider(&backend).await;
        let original_hash = store_hash(backend.path()).unwrap();
        let original_header = fs::read(backend.header_path()).unwrap();

        fs::write(&fault, b"fail staged directory flushes").unwrap();
        let error = provider
            .upgrade_journal_encryption(password())
            .await
            .unwrap_err();
        fs::remove_file(&fault).unwrap();

        assert!(
            format!("{error:#}").contains("Syncing staged journal directory"),
            "{error:#}"
        );
        assert_eq!(store_hash(backend.path()).unwrap(), original_hash);
        assert_eq!(fs::read(backend.header_path()).unwrap(), original_header);
        assert!(provider.journal_encryption_upgrade_available());
        if backend.pending_path().exists() {
            assert!(read_transition(&backend).unwrap().new_hash.is_none());
        }
        assert!(fs::read_dir(directory.path()).unwrap().all(|item| {
            !item
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".myna-previous-")
        }));
        drop(provider);

        let mut reopened = JournalProvider::open(backend.clone()).await.unwrap();
        reopened.unlock(password()).await.unwrap();
        assert_eq!(
            canonical_records(&reopened.records().await.unwrap()),
            canonical_records(&expected)
        );
        reopened
            .upgrade_journal_encryption(password())
            .await
            .unwrap();
        reopened.load_all_entries().await.unwrap();
        assert!(!reopened.journal_encryption_upgrade_available());
        assert_eq!(
            canonical_records(&reopened.records().await.unwrap()),
            canonical_records(&expected)
        );
        reopened.close_for_move().await.unwrap();
    }
}

#[tokio::test]
#[ignore = "requires syscall fault injection; run scripts/test-journal-durability.py"]
async fn failed_recovery_flush_preserves_the_original_until_retry() {
    check_recovery_flush(false).await;
}

#[tokio::test]
#[ignore = "requires syscall fault injection; run scripts/test-journal-durability.py"]
async fn failed_published_store_flush_preserves_the_original_key_header() {
    check_recovery_flush(true).await;
}

async fn check_recovery_flush(published: bool) {
    let fault = PathBuf::from(
        std::env::var_os("MYNA_JOURNAL_DURABILITY_FAULT")
            .expect("Run through scripts/test-journal-durability.py"),
    );
    let directory = tempfile::tempdir().unwrap();
    for backend in backends(directory.path())
        .into_iter()
        .filter(JournalBackend::directory)
    {
        let (mut provider, expected) = legacy_provider(&backend).await;
        let original_hash = store_hash(backend.path()).unwrap();
        let original_header = fs::read(backend.header_path()).unwrap();
        provider.close_for_move().await.unwrap();
        drop(provider);

        let key = JournalKey::generate();
        let header = test_header(&key, password());
        let token = random_token();
        let work = create_transaction_directory(&backend, &token).unwrap();
        let stage = work.join("store");
        let previous = sibling(backend.path(), &format!(".myna-previous-{token}"));
        let encrypted = expected
            .iter()
            .map(|record| encrypt_record(&header, &key, record).unwrap())
            .collect();
        write_encrypted_store(&backend.at(stage.clone()), &header, &key, encrypted).await;
        let transition = Transition {
            version: 2,
            token,
            old_hash: original_hash.clone(),
            new_hash: store_hash(&stage).unwrap(),
            header: Some(header),
            cleanup: None,
        };
        write_json(&backend.pending_path(), &transition).unwrap();
        let original_intent = fs::read(backend.pending_path()).unwrap();

        if published {
            fs::rename(backend.path(), &previous).unwrap();
            fs::rename(&stage, backend.path()).unwrap();
            fs::write(
                &fault,
                fs::canonicalize(backend.path())
                    .unwrap()
                    .as_os_str()
                    .as_encoded_bytes(),
            )
            .unwrap();
        } else {
            fs::write(&fault, b"fail recovery directory flush").unwrap();
        }
        let error = JournalProvider::open(backend.clone()).await.err().unwrap();
        fs::remove_file(&fault).unwrap();
        assert!(
            format!("{error:#}").contains("Syncing staged journal directory"),
            "{error:#}"
        );
        assert_eq!(fs::read(backend.header_path()).unwrap(), original_header);
        assert_eq!(fs::read(backend.pending_path()).unwrap(), original_intent);
        if published {
            assert_eq!(store_hash(backend.path()).unwrap(), transition.new_hash);
            assert_eq!(store_hash(&previous).unwrap(), original_hash);
        } else {
            assert_eq!(store_hash(backend.path()).unwrap(), original_hash);
            assert_eq!(store_hash(&stage).unwrap(), transition.new_hash);
            assert!(!previous.exists());
        }

        let mut reopened = JournalProvider::open(backend.clone()).await.unwrap();
        reopened.unlock(password()).await.unwrap();
        assert!(!reopened.journal_encryption_upgrade_available());
        assert_eq!(
            canonical_records(&reopened.records().await.unwrap()),
            canonical_records(&expected)
        );
        assert!(!backend.pending_path().exists());
        assert!(!work.exists());
        assert!(!previous.exists());
        reopened.close_for_move().await.unwrap();
    }
}
