use super::pq_tests::{
    backends, canonical_records, legacy_provider, password, test_header, write_encrypted_store,
};
use super::*;

struct CleanupFixture {
    backend: JournalBackend,
    records: Vec<JournalRecord>,
    transition: Transition,
    work: PathBuf,
    previous: PathBuf,
    retained_header: Vec<u8>,
    retained_hash: Option<String>,
}

async fn cleanup_fixture(backend: JournalBackend, committed: bool) -> CleanupFixture {
    let (mut provider, records) = legacy_provider(&backend).await;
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
    let mut transition = Transition {
        version: 2,
        token,
        old_hash,
        new_hash: committed.then(|| store_hash(&stage).unwrap().unwrap()),
        header: Some(header.clone()),
        cleanup: None,
    };
    write_json(&backend.pending_path(), &transition).unwrap();
    if committed {
        fs::rename(backend.path(), &previous).unwrap();
        fs::rename(&stage, backend.path()).unwrap();
        write_json(&backend.header_path(), &header).unwrap();
    }
    let retained_header = fs::read(backend.header_path()).unwrap();
    let retained_hash = store_hash(backend.path()).unwrap();
    begin_cleanup(&backend, &mut transition).unwrap();
    CleanupFixture {
        backend,
        records,
        transition,
        work,
        previous,
        retained_header,
        retained_hash,
    }
}

async fn assert_reopens_twice(fixture: &CleanupFixture) {
    assert!(fixture.transition.cleanup.is_some());
    for _ in 0..2 {
        let mut provider = JournalProvider::open(fixture.backend.clone())
            .await
            .unwrap();
        assert!(provider.is_locked());
        assert_eq!(
            fs::read(fixture.backend.header_path()).unwrap(),
            fixture.retained_header
        );
        assert_eq!(
            store_hash(fixture.backend.path()).unwrap(),
            fixture.retained_hash
        );
        provider.unlock(password()).await.unwrap();
        provider.load_all_entries().await.unwrap();
        assert_eq!(
            canonical_records(&provider.records().await.unwrap()),
            canonical_records(&fixture.records)
        );
        provider.close_for_move().await.unwrap();
    }
    assert!(!fixture.backend.pending_path().exists());
    assert!(!fixture.work.exists());
    assert!(!fixture.previous.exists());
}

fn copy_store(source: &Path, destination: &Path) {
    if source.is_dir() {
        fs::create_dir(destination).unwrap();
        for entry in fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            copy_store(&entry.path(), &destination.join(entry.file_name()));
        }
    } else {
        fs::copy(source, destination).unwrap();
    }
}

#[tokio::test]
async fn legacy_cleanup_resumes_using_its_original_sibling_stage_location() {
    let directory = tempfile::tempdir().unwrap();
    for backend in backends(directory.path()) {
        let mut fixture = cleanup_fixture(backend, true).await;
        remove_store(&fixture.work).unwrap();
        let stage = sibling(
            fixture.backend.path(),
            &format!(".myna-stage-{}", fixture.transition.token),
        );
        copy_store(fixture.backend.path(), &stage);
        fixture.transition.version = 1;
        fixture.transition.cleanup = None;
        write_json(&fixture.backend.pending_path(), &fixture.transition).unwrap();
        begin_cleanup(&fixture.backend, &mut fixture.transition).unwrap();
        if stage.is_dir() {
            let removed = fs::read_dir(&stage)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| !is_native_lock(path).unwrap())
                .unwrap();
            fs::remove_file(removed).unwrap();
        } else {
            fs::remove_file(&stage).unwrap();
        }
        assert_reopens_twice(&fixture).await;
        assert!(!stage.exists());
    }
}

#[cfg(any(feature = "file", feature = "vjournal"))]
#[tokio::test]
async fn committed_cleanup_resumes_after_deleting_only_part_of_the_previous_directory() {
    let directory = tempfile::tempdir().unwrap();
    for backend in backends(directory.path())
        .into_iter()
        .filter(JournalBackend::directory)
    {
        let fixture = cleanup_fixture(backend, true).await;
        let removed = fs::read_dir(&fixture.previous)
            .unwrap()
            .map(|item| item.unwrap().path())
            .find(|path| !is_native_lock(path).unwrap())
            .unwrap();
        fs::remove_file(removed).unwrap();
        assert_ne!(
            store_hash(&fixture.previous).unwrap(),
            fixture.transition.old_hash
        );
        assert_reopens_twice(&fixture).await;
    }
}

#[tokio::test]
async fn cleanup_resumes_after_its_inner_ownership_marker_has_been_deleted() {
    for committed in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        for backend in backends(directory.path()) {
            let fixture = cleanup_fixture(backend, committed).await;
            fs::remove_file(fixture.work.join("owner.json")).unwrap();
            assert_reopens_twice(&fixture).await;
        }
    }
}

#[tokio::test]
async fn cleanup_resumes_when_owned_directories_are_already_gone() {
    for committed in [false, true] {
        for removed_previous in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            for backend in backends(directory.path()) {
                let fixture = cleanup_fixture(backend, committed).await;
                remove_store(&fixture.work).unwrap();
                if removed_previous {
                    remove_store(&fixture.previous).unwrap();
                }
                assert_reopens_twice(&fixture).await;
            }
        }
    }
}

#[cfg(unix)]
#[tokio::test]
async fn cleanup_refuses_replaced_targets_and_can_retry_after_the_owned_target_is_restored() {
    for replace_work in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        for backend in backends(directory.path()) {
            let fixture = cleanup_fixture(backend, true).await;
            let previous_hash = store_hash(&fixture.previous).unwrap();
            let work_hash = store_hash(&fixture.work).unwrap();
            let target = if replace_work {
                &fixture.work
            } else {
                &fixture.previous
            };
            let moved = sibling(target, ".retained-for-test");
            fs::rename(target, &moved).unwrap();
            if moved.is_dir() {
                fs::create_dir(target).unwrap();
                fs::write(target.join("unrelated"), "keep unrelated replacement").unwrap();
            } else {
                fs::write(target, "keep unrelated replacement").unwrap();
            }
            let replacement_hash = store_hash(target).unwrap();
            let owned_hash = store_hash(&moved).unwrap();
            let pending = fs::read(fixture.backend.pending_path()).unwrap();

            let error = JournalProvider::open(fixture.backend.clone())
                .await
                .err()
                .unwrap();
            assert!(error.to_string().contains("cleanup target was replaced"));
            assert_eq!(store_hash(target).unwrap(), replacement_hash);
            assert_eq!(store_hash(&moved).unwrap(), owned_hash);
            if replace_work {
                assert_eq!(store_hash(&fixture.previous).unwrap(), previous_hash);
            } else {
                assert_eq!(store_hash(&fixture.work).unwrap(), work_hash);
            }
            assert_eq!(fs::read(fixture.backend.pending_path()).unwrap(), pending);
            assert_eq!(
                store_hash(fixture.backend.path()).unwrap(),
                fixture.retained_hash
            );
            assert_eq!(
                fs::read(fixture.backend.header_path()).unwrap(),
                fixture.retained_header
            );

            remove_store(target).unwrap();
            fs::rename(&moved, target).unwrap();
            assert_reopens_twice(&fixture).await;
        }
    }
}

#[tokio::test]
async fn cleanup_preserves_recovery_material_if_the_retained_store_or_header_changes() {
    for committed in [false, true] {
        for change_header in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            for backend in backends(directory.path()) {
                let fixture = cleanup_fixture(backend, committed).await;
                let work_hash = store_hash(&fixture.work).unwrap();
                let previous_hash = store_hash(&fixture.previous).unwrap();
                let pending = fs::read(fixture.backend.pending_path()).unwrap();
                let mut modified_path = None;
                let mut original_bytes = None;
                if change_header {
                    let key = JournalKey::generate();
                    write_json(
                        &fixture.backend.header_path(),
                        &test_header(&key, password()),
                    )
                    .unwrap();
                } else if fixture.backend.directory() {
                    let path = fixture.backend.path().join("unexpected-file");
                    fs::write(&path, "external journal change").unwrap();
                    modified_path = Some(path);
                } else {
                    original_bytes = Some(fs::read(fixture.backend.path()).unwrap());
                    OpenOptions::new()
                        .append(true)
                        .open(fixture.backend.path())
                        .unwrap()
                        .write_all(b"external journal change")
                        .unwrap();
                }

                let error = JournalProvider::open(fixture.backend.clone())
                    .await
                    .err()
                    .unwrap();
                assert!(error.to_string().contains(if change_header {
                    "Journal key header changed during conversion cleanup"
                } else {
                    "Journal changed during conversion cleanup"
                }));
                assert_eq!(store_hash(&fixture.work).unwrap(), work_hash);
                assert_eq!(store_hash(&fixture.previous).unwrap(), previous_hash);
                assert_eq!(fs::read(fixture.backend.pending_path()).unwrap(), pending);

                if change_header {
                    fs::write(fixture.backend.header_path(), &fixture.retained_header).unwrap();
                } else if let Some(path) = modified_path {
                    fs::remove_file(path).unwrap();
                } else {
                    fs::write(fixture.backend.path(), original_bytes.unwrap()).unwrap();
                }
                assert_reopens_twice(&fixture).await;
            }
        }
    }
}
