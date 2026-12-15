use super::*;

pub(super) fn password() -> SecretString {
    SecretString::from("post quantum migration test password".to_owned())
}

pub(super) fn backends(root: &Path) -> Vec<JournalBackend> {
    vec![
        #[cfg(feature = "json")]
        JournalBackend::Json(root.join("entries.json")),
        #[cfg(feature = "sqlite")]
        JournalBackend::Sqlite(root.join("entries.db")),
        #[cfg(feature = "file")]
        JournalBackend::File(root.join("files"), crate::FileFormat::Plain),
        #[cfg(feature = "vjournal")]
        JournalBackend::Vjournal(root.join("calendar")),
    ]
}

pub(super) fn draft() -> EntryDraft {
    let mut draft = EntryDraft::new(
        DateTime::parse_from_rfc3339("2026-02-03T04:05:06.123456789Z")
            .unwrap()
            .to_utc(),
        "migration private title".into(),
        vec!["migration-private-tag".into()],
        Some(3),
    )
    .with_content("migration private body 日本語 🦀".into());
    draft.mood = Some(crate::Mood::High);
    draft.journal_prompt = Some(crate::JournalPrompt {
        id: "migration-prompt".into(),
        mood: crate::Mood::High,
        topic: "migration private topic".into(),
        text: "migration private prompt".into(),
    });
    draft
}

pub(super) fn test_header(key: &JournalKey, password: SecretString) -> Header {
    // Test fixtures use a cheap KDF; the migration itself uses the production work factor.
    let mut recipient = age::scrypt::Recipient::new(password);
    recipient.set_work_factor(1);
    Header {
        format: HEADER_FORMAT.into(),
        version: key.header_version(),
        identity: key.to_public(),
        wrapped_key: age::encrypt_and_armor(&recipient, key.to_string().expose_secret().as_bytes())
            .unwrap(),
    }
}

pub(super) fn canonical_records(records: &[JournalRecord]) -> Vec<String> {
    let mut values = records
        .iter()
        .cloned()
        .map(|mut record| {
            record.entry.id = 0;
            serde_json::to_string(&record).unwrap()
        })
        .collect::<Vec<_>>();
    values.sort();
    values
}

fn bytes_under(path: &Path) -> Vec<u8> {
    if path.is_file() {
        return fs::read(path).unwrap();
    }
    fs::read_dir(path)
        .unwrap()
        .flat_map(|item| bytes_under(&item.unwrap().path()))
        .collect()
}

fn assert_pq_ciphertext(entry: &Entry) {
    let protection = entry.protection.as_ref().unwrap();
    assert_eq!(protection.version, RECORD_VERSION);
    let mut bytes = Vec::new();
    age::armor::ArmoredReader::new(protection.ciphertext.as_bytes())
        .read_to_end(&mut bytes)
        .unwrap();
    let bytes = String::from_utf8_lossy(&bytes);
    assert!(bytes.contains("\n-> mlkem768x25519 "));
    assert!(!bytes.contains("\n-> X25519 "));
}

pub(super) async fn legacy_provider(
    backend: &JournalBackend,
) -> (JournalProvider, Vec<JournalRecord>) {
    let mut provider = JournalProvider::open(backend.clone()).await.unwrap();
    provider.add_entry(draft()).await.unwrap();
    let records = provider.records().await.unwrap();
    let key = JournalKey::Legacy(crate::protection::new_journal_key());
    let header = test_header(&key, password());
    let old_hash = store_hash(backend.path()).unwrap();
    provider
        .convert(records.clone(), Some(header), Some(key), old_hash)
        .await
        .unwrap();
    provider.load_all_entries().await.unwrap();
    (provider, records)
}

pub(super) async fn write_encrypted_store(
    backend: &JournalBackend,
    header: &Header,
    key: &JournalKey,
    encrypted: Vec<Entry>,
) {
    if backend.directory() {
        crate::persistence::create_private_dirs(backend.path()).unwrap();
    }
    #[cfg(feature = "json")]
    if matches!(backend, JournalBackend::Json(_)) {
        write_json(backend.path(), &Vec::<Entry>::new()).unwrap();
    }
    let mut native = Native::open(backend).await.unwrap();
    let marker = JournalRecord {
        entry: Entry::new(
            0,
            DateTime::UNIX_EPOCH,
            "Journal marker".into(),
            String::new(),
            Vec::new(),
            None,
        ),
        native_metadata: None,
    };
    let marker = encrypt_record_identity(header, key, &marker, header.identity.clone()).unwrap();
    for entry in std::iter::once(marker).chain(encrypted) {
        native_await!(&mut native, add_entry, EntryDraft::from_entry(entry)).unwrap();
    }
    native.close().await;
}

#[tokio::test]
async fn backup_rejects_a_wrapped_key_truncated_after_the_age_header() {
    let dir = tempfile::tempdir().unwrap();
    let backend = backends(dir.path()).remove(0);
    let (mut provider, _) = legacy_provider(&backend).await;
    provider.close_for_move().await.unwrap();
    drop(provider);
    let mut header = read_header(&backend).unwrap().unwrap();
    let footer = header
        .wrapped_key
        .rfind("-----END AGE ENCRYPTED FILE-----")
        .unwrap();
    header.wrapped_key.truncate(footer);
    write_json(&backend.header_path(), &header).unwrap();
    let error = backend.validate_backup().await.unwrap_err();
    assert!(
        error.to_string().contains("Invalid journal key"),
        "{error:#}"
    );
}

#[tokio::test]
#[cfg(any(feature = "file", feature = "vjournal"))]
async fn protected_backup_rejects_unreadable_files_even_with_an_intact_marker() {
    let dir = tempfile::tempdir().unwrap();
    for backend in backends(dir.path())
        .into_iter()
        .filter(JournalBackend::directory)
    {
        let (mut provider, _) = legacy_provider(&backend).await;
        provider.close_for_move().await.unwrap();
        drop(provider);
        backend.validate_backup().await.unwrap();
        let invalid = backend.path().join(match &backend {
            #[cfg(feature = "file")]
            JournalBackend::File(..) => "unreadable.md",
            #[cfg(feature = "vjournal")]
            JournalBackend::Vjournal(_) => "unreadable.ics",
            #[allow(unreachable_patterns)]
            _ => unreachable!(),
        });
        fs::write(&invalid, "damaged journal entry").unwrap();
        let error = backend.validate_backup().await.unwrap_err();
        assert!(error.to_string().contains("unreadable"), "{error:#}");
        assert_eq!(
            fs::read_to_string(invalid).unwrap(),
            "damaged journal entry"
        );
    }
}

#[tokio::test]
async fn legacy_backup_requires_its_header_on_every_backend() {
    let dir = tempfile::tempdir().unwrap();
    for backend in backends(dir.path()) {
        let (mut provider, _) = legacy_provider(&backend).await;
        provider.close_for_move().await.unwrap();
        drop(provider);
        backend.validate_backup().await.unwrap();
        fs::remove_file(backend.header_path()).unwrap();
        let error = backend.validate_backup().await.unwrap_err();
        assert!(error.to_string().contains("missing its key header"));
    }
}

#[tokio::test]
async fn legacy_journals_upgrade_all_backends_without_losing_fields_or_metadata() {
    let dir = tempfile::tempdir().unwrap();
    for backend in backends(dir.path()) {
        let (mut provider, expected) = legacy_provider(&backend).await;
        assert!(provider.journal_encryption_upgrade_available());
        let before_header = fs::read(backend.header_path()).unwrap();
        let before_store = store_hash(backend.path()).unwrap();

        assert!(
            provider
                .upgrade_journal_encryption(SecretString::from("wrong password".to_owned()))
                .await
                .is_err()
        );
        assert_eq!(fs::read(backend.header_path()).unwrap(), before_header);
        assert_eq!(store_hash(backend.path()).unwrap(), before_store);
        assert!(!backend.pending_path().exists());

        provider
            .upgrade_journal_encryption(password())
            .await
            .unwrap();
        provider.load_all_entries().await.unwrap();
        assert!(!provider.journal_encryption_upgrade_available());
        assert_eq!(provider.header.as_ref().unwrap().version, 2);
        assert_ne!(fs::read(backend.header_path()).unwrap(), before_header);
        assert_ne!(store_hash(backend.path()).unwrap(), before_store);
        assert_eq!(
            canonical_records(&provider.records().await.unwrap()),
            canonical_records(&expected)
        );
        let native = provider.native.as_mut().unwrap();
        for entry in native_await!(native, load_all_entries).unwrap() {
            assert_pq_ciphertext(&entry);
        }
        for canary in [
            "migration private title",
            "migration private body",
            "migration-private-tag",
            "migration private prompt",
            "migration private topic",
            "2026-02-03",
        ] {
            assert!(
                !String::from_utf8_lossy(&bytes_under(dir.path())).contains(canary),
                "plaintext leaked for {backend:?}"
            );
        }
        provider.close_for_move().await.unwrap();
        drop(provider);

        let mut reopened = JournalProvider::open(backend.clone()).await.unwrap();
        assert!(reopened.is_locked());
        reopened.unlock(password()).await.unwrap();
        assert_eq!(
            canonical_records(&reopened.records().await.unwrap()),
            canonical_records(&expected)
        );
        reopened.close_for_move().await.unwrap();
    }
}

#[tokio::test]
async fn new_journals_use_only_hybrid_recipients_and_password_rotation_preserves_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let backend = backends(dir.path()).remove(0);
    let mut provider = JournalProvider::open(backend.clone()).await.unwrap();
    provider.add_entry(draft()).await.unwrap();
    provider
        .enable_journal_protection(password(), None)
        .await
        .unwrap();
    provider.load_all_entries().await.unwrap();
    assert!(!provider.journal_encryption_upgrade_available());
    let identity = provider.header.as_ref().unwrap().identity.clone();
    assert!(identity.parse::<age::pq::Recipient>().is_ok());
    for entry in native_await!(provider.native.as_mut().unwrap(), load_all_entries).unwrap() {
        assert_pq_ciphertext(&entry);
    }
    let before = store_hash(backend.path()).unwrap();
    let new_password = SecretString::from("replacement migration password".to_owned());
    provider
        .change_journal_password(password(), new_password.clone())
        .await
        .unwrap();
    assert_eq!(provider.header.as_ref().unwrap().identity, identity);
    assert_eq!(store_hash(backend.path()).unwrap(), before);
    provider.close_for_move().await.unwrap();
    drop(provider);

    let mut reopened = JournalProvider::open(backend).await.unwrap();
    assert!(reopened.unlock(password()).await.is_err());
    reopened.unlock(new_password).await.unwrap();
    assert_eq!(reopened.load_all_entries().await.unwrap().len(), 1);
    reopened.close_for_move().await.unwrap();
}

#[tokio::test]
async fn corrupt_legacy_records_cannot_be_published_as_an_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let backend = backends(dir.path()).remove(0);
    let (mut provider, _) = legacy_provider(&backend).await;
    let native = provider.native.as_mut().unwrap();
    let entries = native_await!(native, load_all_entries).unwrap();
    let mut entry = entries
        .iter()
        .find(|entry| !is_marker(provider.header.as_ref().unwrap(), entry))
        .unwrap()
        .clone();
    let marker = entries
        .iter()
        .find(|entry| is_marker(provider.header.as_ref().unwrap(), entry))
        .unwrap();
    entry.protection.as_mut().unwrap().ciphertext =
        marker.protection.as_ref().unwrap().ciphertext.clone();
    native_await!(native, update_entry, entry).unwrap();
    let before_store = store_hash(backend.path()).unwrap();
    let before_header = fs::read(backend.header_path()).unwrap();

    assert!(
        provider
            .upgrade_journal_encryption(password())
            .await
            .is_err()
    );
    assert_eq!(store_hash(backend.path()).unwrap(), before_store);
    assert_eq!(fs::read(backend.header_path()).unwrap(), before_header);
    assert!(!backend.pending_path().exists());
}

#[derive(Deserialize)]
struct LegacyFixture {
    password: String,
    header: Header,
    cases: Vec<LegacyCase>,
}

#[derive(Deserialize)]
struct LegacyCase {
    expected: JournalRecord,
    encrypted_record: Entry,
}

#[tokio::test]
async fn historical_age_fixture_migrates_with_authenticated_dates_and_native_metadata() {
    let fixture: LegacyFixture =
        serde_json::from_str(include_str!("../../tests/fixtures/age-0.12.1.json")).unwrap();
    let password = SecretString::from(fixture.password);
    let key = unwrap_key(&fixture.header, &password).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let backend = backends(dir.path()).remove(0);
    let expected = fixture
        .cases
        .iter()
        .map(|case| case.expected.clone())
        .collect::<Vec<_>>();
    write_encrypted_store(
        &backend,
        &fixture.header,
        &key,
        fixture
            .cases
            .into_iter()
            .map(|case| case.encrypted_record)
            .collect(),
    )
    .await;
    write_json(&backend.header_path(), &fixture.header).unwrap();

    let mut provider = JournalProvider::open(backend).await.unwrap();
    provider.unlock(password.clone()).await.unwrap();
    provider.upgrade_journal_encryption(password).await.unwrap();
    provider.load_all_entries().await.unwrap();
    assert_eq!(
        canonical_records(&provider.records().await.unwrap()),
        canonical_records(&expected)
    );
    provider.close_for_move().await.unwrap();
}

#[tokio::test]
async fn pq_migration_recovers_matching_ciphertext_and_header_at_each_publication_phase() {
    for phase in 0..5 {
        let dir = tempfile::tempdir().unwrap();
        let backend = backends(dir.path()).remove(0);
        let (mut provider, records) = legacy_provider(&backend).await;
        let old_header = fs::read(backend.header_path()).unwrap();
        let old_hash = store_hash(backend.path()).unwrap();
        provider.close_for_move().await.unwrap();
        drop(provider);
        let key = JournalKey::generate();
        let header = test_header(&key, password());
        let token = random_token();
        let work = create_transaction_directory(&backend, &token).unwrap();
        let stage = work.join("store");
        let previous = sibling(backend.path(), &format!(".myna-previous-{token}"));
        let encrypted = records
            .iter()
            .map(|record| encrypt_record(&header, &key, record).unwrap())
            .collect();
        write_encrypted_store(&backend.at(stage.clone()), &header, &key, encrypted).await;
        let tx = Transition {
            version: 2,
            cleanup: None,
            token,
            old_hash: old_hash.clone(),
            new_hash: (phase > 0).then(|| store_hash(&stage).unwrap().unwrap()),
            header: Some(header.clone()),
        };
        write_json(&backend.pending_path(), &tx).unwrap();
        if phase >= 2 {
            fs::rename(backend.path(), &previous).unwrap();
        }
        if phase >= 3 {
            fs::rename(&stage, backend.path()).unwrap();
        }
        if phase == 4 {
            write_json(&backend.header_path(), &header).unwrap();
        }

        let mut reopened = JournalProvider::open(backend.clone()).await.unwrap();
        assert!(!backend.pending_path().exists());
        assert!(!work.exists());
        assert!(!previous.exists());
        assert_eq!(reopened.journal_encryption_upgrade_available(), phase == 0);
        if phase == 0 {
            assert_eq!(fs::read(backend.header_path()).unwrap(), old_header);
            assert_eq!(store_hash(backend.path()).unwrap(), old_hash);
        } else {
            assert_eq!(reopened.header.as_ref().unwrap().identity, header.identity);
        }
        reopened.unlock(password()).await.unwrap();
        assert_eq!(
            canonical_records(&reopened.records().await.unwrap()),
            canonical_records(&records)
        );
        reopened.close_for_move().await.unwrap();
    }
}

#[test]
fn pq_records_reject_version_downgrades_and_public_recipient_forgeries() {
    let key = JournalKey::generate();
    let header = test_header(&key, password());
    let record = JournalRecord {
        entry: Entry::from_draft(1, draft()),
        native_metadata: Some("migration private metadata".into()),
    };
    let mut entry = encrypt_record(&header, &key, &record).unwrap();
    entry.protection.as_mut().unwrap().version = LEGACY_RECORD_VERSION;
    assert!(decrypt_record(&header, &key, entry).is_err());
    let mut downgraded = header.clone();
    downgraded.version = 1;
    assert!(validate_header(&downgraded).is_err());

    let identity = crate::protection::new_note_identity();
    let forged = Payload {
        format: RECORD_FORMAT.into(),
        journal: header.identity.clone(),
        identity: identity.clone(),
        record,
        authentication: [0; 32],
    };
    let recipient = header.identity.parse::<age::pq::Recipient>().unwrap();
    let ciphertext =
        age::encrypt_and_armor(&recipient, &serde_json::to_vec(&forged).unwrap()).unwrap();
    let entry = Entry::new(
        1,
        DateTime::UNIX_EPOCH,
        "Locked entry".into(),
        String::new(),
        Vec::new(),
        None,
    )
    .with_protection(EncryptedNote {
        version: RECORD_VERSION,
        identity,
        ciphertext,
    });
    let error = decrypt_record(&header, &key, entry).unwrap_err();
    assert!(error.to_string().contains("authentication failed"));
}

#[test]
fn journal_headers_reject_wrapped_private_keys_from_the_other_encryption_version() {
    let legacy = JournalKey::Legacy(crate::protection::new_journal_key());
    let pq = JournalKey::generate();
    for (wrapped, advertised) in [(&legacy, &pq), (&pq, &legacy)] {
        let mut header = test_header(wrapped, password());
        header.version = advertised.header_version();
        header.identity = advertised.to_public();
        validate_header(&header).unwrap();
        let error = unwrap_key(&header, &password()).err().unwrap();
        assert_eq!(error.to_string(), "Invalid journal key");
    }
}

#[tokio::test]
async fn damaged_committed_staging_never_discards_the_original_journal_or_key_header() {
    for renamed in [false, true] {
        for missing in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let backend = backends(dir.path()).remove(0);
            let (mut provider, records) = legacy_provider(&backend).await;
            let old_header = fs::read(backend.header_path()).unwrap();
            let old_hash = store_hash(backend.path()).unwrap();
            provider.close_for_move().await.unwrap();
            drop(provider);

            let key = JournalKey::generate();
            let header = test_header(&key, password());
            let token = random_token();
            let work = create_transaction_directory(&backend, &token).unwrap();
            let stage = work.join("store");
            let previous = sibling(backend.path(), &format!(".myna-previous-{token}"));
            let encrypted = records
                .iter()
                .map(|record| encrypt_record(&header, &key, record).unwrap())
                .collect();
            write_encrypted_store(&backend.at(stage.clone()), &header, &key, encrypted).await;
            let tx = Transition {
                version: 2,
                cleanup: None,
                token,
                old_hash: old_hash.clone(),
                new_hash: store_hash(&stage).unwrap(),
                header: Some(header),
            };
            write_json(&backend.pending_path(), &tx).unwrap();
            let pending = fs::read(backend.pending_path()).unwrap();
            if renamed {
                fs::rename(backend.path(), &previous).unwrap();
            }
            if missing {
                remove_store(&stage).unwrap();
            } else if stage.is_dir() {
                fs::write(stage.join("unexpected-file"), "damaged staging").unwrap();
            } else {
                OpenOptions::new()
                    .append(true)
                    .open(&stage)
                    .unwrap()
                    .write_all(b"damaged staging")
                    .unwrap();
            }
            let damaged_hash = store_hash(&stage).unwrap();

            let error = recover(&backend).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("staged data is missing or changed")
            );
            assert_eq!(fs::read(backend.header_path()).unwrap(), old_header);
            assert_eq!(fs::read(backend.pending_path()).unwrap(), pending);
            assert_eq!(store_hash(&stage).unwrap(), damaged_hash);
            assert!(work.exists());
            if renamed {
                assert!(!backend.path().exists());
                assert_eq!(store_hash(&previous).unwrap(), old_hash);
            } else {
                assert!(!previous.exists());
                assert_eq!(store_hash(backend.path()).unwrap(), old_hash);
            }
        }
    }
}
