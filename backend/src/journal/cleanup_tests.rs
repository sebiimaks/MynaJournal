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
async fn cleanup_rechecks_in_place_edits_including_surviving_directory_children() {
    for version in [3, 4] {
        let directory = tempfile::tempdir().unwrap();
        for backend in backends(directory.path()) {
            let mut fixture = cleanup_fixture(backend, true).await;
            if version == 3 {
                fixture.transition.version = 3;
                fixture.transition.cleanup.as_mut().unwrap().contents = None;
                write_json(&fixture.backend.pending_path(), &fixture.transition).unwrap();
            }
            let path = if fixture.previous.is_dir() {
                let mut files = fs::read_dir(&fixture.previous)
                    .unwrap()
                    .map(|item| item.unwrap().path())
                    .filter(|path| !is_native_lock(path).unwrap());
                if version == 4 {
                    fs::remove_file(files.next().unwrap()).unwrap();
                }
                files.next().unwrap()
            } else {
                fixture.previous.clone()
            };
            let pending = fs::read(fixture.backend.pending_path()).unwrap();
            let work = store_hash(&fixture.work).unwrap();
            let original = fs::read(&path).unwrap();
            let mut changed = original.clone();
            changed[0] ^= 1;
            fs::write(&path, &changed).unwrap();
            let error = recover(&fixture.backend).unwrap_err();
            assert!(
                error.to_string().contains("cleanup target changed"),
                "{error:#}"
            );
            assert_eq!(fs::read(&path).unwrap(), changed);
            assert_eq!(store_hash(&fixture.work).unwrap(), work);
            assert_eq!(fs::read(fixture.backend.pending_path()).unwrap(), pending);
            fs::write(&path, original).unwrap();
            assert_reopens_twice(&fixture).await;
        }
    }
}

#[tokio::test]
async fn interrupted_conversion_does_not_claim_unrelated_staging_files() {
    let directory = tempfile::tempdir().unwrap();
    let mut fixture = cleanup_fixture(backends(directory.path()).remove(0), true).await;
    fixture.transition.version = 2;
    fixture.transition.cleanup = None;
    write_json(&fixture.backend.pending_path(), &fixture.transition).unwrap();
    let added = fixture.work.join("unexpected");
    fs::write(&added, "unrelated content").unwrap();
    let error = recover(&fixture.backend).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Unexpected journal staging data")
    );
    assert_eq!(fs::read_to_string(&added).unwrap(), "unrelated content");
    assert!(fixture.previous.exists());
    assert!(fixture.backend.pending_path().exists());
    fs::remove_file(added).unwrap();
    recover(&fixture.backend).unwrap();
    assert!(!fixture.backend.pending_path().exists());
}

#[tokio::test]
async fn cleanup_preserves_added_children_and_changed_staging_files_before_removing_anything() {
    let directory = tempfile::tempdir().unwrap();
    for backend in backends(directory.path()) {
        let fixture = cleanup_fixture(backend, true).await;
        let previous = store_hash(&fixture.previous).unwrap();
        let pending = fs::read(fixture.backend.pending_path()).unwrap();
        let owner = fixture.work.join("owner.json");
        let original = fs::read(&owner).unwrap();
        for path in [fixture.work.join("added"), owner.clone()] {
            fs::write(&path, "unrelated content").unwrap();
            let error = recover(&fixture.backend).unwrap_err();
            assert!(
                error.to_string().contains("cleanup target changed"),
                "{error:#}"
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), "unrelated content");
            assert_eq!(store_hash(&fixture.previous).unwrap(), previous);
            assert_eq!(fs::read(fixture.backend.pending_path()).unwrap(), pending);
            if path == owner {
                fs::write(&owner, &original).unwrap();
            } else {
                fs::remove_file(path).unwrap();
            }
        }
        assert_reopens_twice(&fixture).await;
    }
}

#[cfg(any(feature = "file", feature = "vjournal"))]
#[tokio::test]
async fn large_cleanup_inventories_reopen_without_storing_private_filenames() {
    let directory = tempfile::tempdir().unwrap();
    let backend = backends(directory.path())
        .into_iter()
        .find(JournalBackend::directory)
        .unwrap();
    let mut fixture = cleanup_fixture(backend, true).await;
    for i in 0..512 {
        fs::write(
            fixture.previous.join(format!("private-filename-{i}")),
            "private content",
        )
        .unwrap();
    }
    fixture.transition.version = 2;
    fixture.transition.cleanup = None;
    fixture.transition.old_hash = store_hash(&fixture.previous).unwrap();
    begin_cleanup(&fixture.backend, &mut fixture.transition).unwrap();
    let pending = fs::read_to_string(fixture.backend.pending_path()).unwrap();
    assert!(pending.len() > 32768);
    assert!(!pending.contains("private-filename-"));
    assert!(!pending.contains("private content"));
    assert_reopens_twice(&fixture).await;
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
