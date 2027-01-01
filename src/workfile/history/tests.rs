use super::*;

pub(super) struct Fixture(pub PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(super) fn project() -> Result<(Fixture, Library)> {
    let root = Fixture(std::env::temp_dir().join(format!("nova-snap-{}", library::stamp())));
    fs::create_dir(&root.0)?;
    let dir = root.0.join("工程");
    manage::create(&dir, "station", None)?;
    Ok((root, Library::at(canonical(&dir)?)))
}
#[test]
fn content_deduplicates_and_restore_is_itself_undoable() -> Result<()> {
    let (root, lib) = project()?;
    let base = history_dir(&lib);
    let private = lib.0.join(".forge/references");
    fs::create_dir_all(&private)?;
    fs::write(private.join("private.jpg"), b"private")?;
    let original = transfer::project_sources(&lib, false)?;
    assert!(list(&lib)?.snapshots.is_empty() && !base.exists());
    let first = snapshot(&lib, "冷却井")?;
    let count = || fs::read_dir(base.join("objects")).unwrap().count();
    assert_eq!(count(), original.values().collect::<HashSet<_>>().len());
    assert_eq!(first.file_count, original.len());
    let second = snapshot(&lib, "duplicate bytes")?;
    assert_ne!(first.id, second.id);
    assert_eq!(count(), original.values().collect::<HashSet<_>>().len());
    let same = diff(&lib, &first.id)?;
    assert!(restore(&lib, &first.id, &same.current_revision)?.safety_snapshot.is_none());
    assert_eq!(list(&lib)?.snapshots.len(), 2);
    let new = lib.0.join("models/gear.glb");
    fs::create_dir_all(new.parent().unwrap())?;
    fs::write(&new, b"new")?;
    fs::remove_file(lib.0.join("content/camp.json"))?;
    fs::write(lib.0.join(SCRIPT), "function frame(){}")?;
    fs::write(private.join("private.jpg"), b"kept")?;
    fs::write(lib.0.join("notes.txt"), b"personal")?;
    manage::rename(&lib, "编辑后的地堡", None, None)?;
    let later = transfer::project_sources(&lib, false)?;
    let comparison = diff(&lib, &first.id)?;
    assert_eq!(comparison.changes.len(), 4);
    assert!(restore(&lib, &first.id, &same.current_revision).is_err());
    assert_eq!(later, transfer::project_sources(&lib, false)?);
    let report = restore(&lib, &first.id, &comparison.current_revision)?;
    assert_eq!(report.changed, 4);
    assert_eq!(original, transfer::project_sources(&lib, false)?);
    assert_eq!(fs::read(private.join("private.jpg"))?, b"kept");
    assert_eq!(fs::read(lib.0.join("notes.txt"))?, b"personal");
    assert!(crate::portable::preview(&lib, false)?.is_file());
    let undo = report.safety_snapshot.unwrap();
    assert_eq!(list(&lib)?.snapshots[0].id, undo);
    restore(&lib, &undo, &diff(&lib, &undo)?.current_revision)?;
    assert_eq!(later, transfer::project_sources(&lib, false)?);
    fs::write(
        lib.0.join("content/camp.json"),
        fs::read(base.join("objects").join(&original[Path::new("content/camp.json")]))?,
    )?;
    for op in ["backup", "duplicate"] {
        let copy = Library::at(root.0.join(op));
        manage::copy(&lib, &copy.0, op, None)?;
        assert!(!history_dir(&copy).exists());
    }
    Ok(())
}

#[test]
fn damaged_content_invalid_records_and_locks_do_not_replace_work() -> Result<()> {
    let (_tmp, lib) = project()?;
    let store = History::open(&lib)?;
    let first = snapshot(&lib, "initial")?;
    let record = store.record(&first.id)?;
    let source = lib.0.join(SCRIPT);
    fs::write(&source, "current")?;
    let cmp = diff(&lib, &first.id)?;
    let lock = lib.lock()?;
    assert!(snapshot(&lib, "busy").is_err());
    assert!(restore(&lib, &first.id, &cmp.current_revision).is_err());
    drop(lock);
    let blob = store.object(&record.files[SCRIPT])?;
    fs::write(blob, b"damaged")?;
    assert!(restore(&lib, &first.id, &cmp.current_revision).is_err());
    assert_eq!(fs::read(&source)?, b"current");
    assert!(!store.base.join(PENDING).exists());
    fs::write(store.base.join("snapshots").join(format!("{}.json", first.id)), b"{}")?;
    assert!(diff(&lib, &first.id).is_err());
    assert_eq!(list(&lib)?.unreadable, 1);
    assert!(diff(&lib, "../../file").is_err());
    for unsafe_path in [
        "../game.md",
        "scripts/../../game.md",
        "scripts/.env.js",
        ".forge/references/a.jpg",
        "src/node_modules/a.js",
        "web/C:foo.js",
        "web/x\\y.json",
        "scripts//a.js",
        "Builds/config.json",
        "web/../game.json",
        "settings.json",
        "nova.json/a.txt",
        "assets/.git/config",
    ] {
        assert!(store::relative(unsafe_path).is_err(), "{unsafe_path}");
    }
    assert!(store::relative("web.json").is_ok());
    Ok(())
}

#[test]
fn snapshots_are_bound_to_the_open_project_and_version() -> Result<()> {
    let (tmp, mut lib) = project()?;
    let first = snapshot(&lib, "start")?;
    let store = History::open(&lib)?;
    let mut record = store.record(&first.id)?;
    record.project_id = "wrong".into();
    let bytes = serde_json::to_vec(&record)?;
    let bad = digest(&bytes);
    fs::write(store.base.join("snapshots").join(format!("{bad}.json")), bytes)?;
    assert!(diff(&lib, &bad).is_err());
    let cmp = diff(&lib, &first.id)?;
    lib.bind(&store.directory, &store.project)?;
    let copy = tmp.0.join("backup");
    manage::copy(&lib, &copy, "backup", None)?;
    fs::rename(&lib.0, tmp.0.join("original"))?;
    fs::rename(copy, &lib.0)?;
    assert!(snapshot(&lib, "wrong folder").is_err());
    assert!(restore(&lib, &first.id, &cmp.current_revision).is_err());
    assert!(!history_dir(&lib).exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_to_foreign_sources_and_objects_are_rejected() -> Result<()> {
    use std::os::unix::fs::symlink;
    let (tmp, lib) = project()?;
    let foreign = tmp.0.join("foreign");
    fs::write(&foreign, b"foreign")?;
    let first = snapshot(&lib, "initial")?;
    let store = History::open(&lib)?;
    let record = store.record(&first.id)?;
    let object = store.object(&record.files[SCRIPT])?;
    let source = lib.0.join(SCRIPT);
    fs::write(&source, b"current")?;
    let cmp = diff(&lib, &first.id)?;
    fs::remove_file(&object)?;
    symlink(&foreign, &object)?;
    assert!(restore(&lib, &first.id, &cmp.current_revision).is_err());
    fs::rename(lib.0.join("scripts"), tmp.0.join("outside"))?;
    symlink(tmp.0.join("outside"), lib.0.join("scripts"))?;
    assert!(restore(&lib, &first.id, &cmp.current_revision).is_err());
    assert_eq!(fs::read(&source)?, b"current");
    assert_eq!(fs::read(&foreign)?, b"foreign");
    Ok(())
}

#[test]
fn broken_entry_can_be_repaired_but_not_installed_as_a_valid_game() -> Result<()> {
    let (_tmp, lib) = project()?;
    let original = snapshot(&lib, "working")?;
    fs::write(lib.0.join(ENTRY), b"unreadable game")?;
    let broken = diff(&lib, &original.id)?;
    let repaired = restore(&lib, &original.id, &broken.current_revision)?.safety_snapshot.unwrap();
    let valid = transfer::project_sources(&lib, false)?;
    assert!(restore(&lib, &repaired, &diff(&lib, &repaired)?.current_revision).is_err());
    assert_eq!(valid, transfer::project_sources(&lib, false)?);
    assert!(Library::open(&lib.0, false).is_ok());
    Ok(())
}

#[test]
fn brief_limit_is_checked_at_creation_and_before_commit() -> Result<()> {
    let (_tmp, lib) = project()?;
    let start = snapshot(&lib, "working")?;
    let brief = lib.0.join(design::BRIEF);
    fs::write(&brief, "x".repeat(5001))?;
    assert!(snapshot(&lib, "unopenable").is_err());
    let invalid =
        restore(&lib, &start.id, &diff(&lib, &start.id)?.current_revision)?.safety_snapshot.unwrap();
    let before = transfer::project_sources(&lib, false)?;
    assert!(restore(&lib, &invalid, &diff(&lib, &invalid)?.current_revision).is_err());
    assert_eq!(transfer::project_sources(&lib, false)?, before);
    assert!(design::Design::load(&lib)?.active.is_some());
    Ok(())
}

#[test]
fn only_changing_case_restores_both_spellings() -> Result<()> {
    let (_tmp, lib) = project()?;
    let name = lib.0.join("content/camp.json");
    let orig = snapshot(&lib, "lower")?;
    let other = name.with_file_name("Camp.json");
    fs::rename(&name, name.with_file_name("tmp.json"))?;
    fs::rename(name.with_file_name("tmp.json"), &other)?;
    let review = diff(&lib, &orig.id)?;
    assert_eq!(review.changes.len(), 2);
    let undo = restore(&lib, &orig.id, &review.current_revision)?.safety_snapshot.unwrap();
    let check = |expected: &str| -> Result<()> {
        let keys = transfer::project_sources(&lib, false)?;
        assert!(keys.contains_key(Path::new(expected)));
        Ok(())
    };
    check("content/camp.json")?;
    restore(&lib, &undo, &diff(&lib, &undo)?.current_revision)?;
    check("content/Camp.json")?;
    Ok(())
}

#[test]
fn missing_parked_original_recovers_from_immutable_object() -> Result<()> {
    let (_tmp, lib) = project()?;
    let first = snapshot(&lib, "first")?;
    let path = lib.0.join(design::BRIEF);
    fs::write(&path, b"later")?;
    interrupt_restore(&lib, &first.id)?;
    let folder = fs::read_dir(history_dir(&lib).join("retained"))?.next().unwrap()?.path();
    fs::remove_file(folder.join("old-0"))?;
    let ticket = Recovery::load(&lib)?.unwrap();
    let blob = history_dir(&lib).join("objects").join(digest(b"later"));
    fs::remove_file(&blob)?;
    assert!(ticket.rollback().is_err());
    assert!(history_dir(&lib).join(PENDING).exists());
    fs::write(blob, b"later")?;
    ticket.rollback()?;
    assert_eq!(fs::read(path)?, b"later");
    assert!(Recovery::load(&lib)?.is_none());
    Ok(())
}

#[test]
fn held_descriptors_preserve_edits_before_and_after_commit() -> Result<()> {
    use std::io::Write;
    for interrupted in [true, false] {
        let (_tmp, lib) = project()?;
        let original = snapshot(&lib, "target")?;
        let path = lib.0.join(design::BRIEF);
        fs::write(&path, b"existing")?;
        let mut editor = fs::OpenOptions::new().append(true).open(&path)?;
        if interrupted {
            interrupt_restore(&lib, &original.id)?;
        } else {
            restore(&lib, &original.id, &diff(&lib, &original.id)?.current_revision)?;
        }
        editor.write_all(b" late edit")?;
        editor.sync_all()?;
        if interrupted {
            Recovery::load(&lib)?.unwrap().rollback()?;
            assert_eq!(fs::read(&path)?, b"existing");
        }
        let id = &list(&lib)?.snapshots[0].id;
        let originals = retained(&lib)?.join(id);
        assert_eq!(fs::read(originals.join("old-0"))?, b"existing late edit");
        let index: Value = serde_json::from_slice(&fs::read(originals.join("files.json"))?)?;
        assert_eq!(index["old-0"], design::BRIEF);
        assert_eq!(fs::read(History::open(&lib)?.object(&digest(b"existing"))?)?, b"existing");
    }
    Ok(())
}

#[test]
fn aliased_parent_folders_are_detected_before_any_moves() -> Result<()> {
    for empty in [true, false] {
        let (_tmp, lib) = project()?;
        let dir = lib.0.join("content/Room");
        let other = dir.with_file_name("room");
        fs::create_dir_all(dir.join("maps"))?;
        fs::write(dir.join("maps/a.json"), b"target")?;
        let target = snapshot(&lib, "room")?;
        fs::rename(&dir, dir.with_file_name("intermediate"))?;
        fs::rename(dir.with_file_name("intermediate"), &other)?;
        if empty {
            fs::remove_file(other.join("maps/a.json"))?;
        } else {
            fs::write(other.join("maps/a.json"), b"changed")?;
        }
        let aliases = dir.exists();
        let previous = transfer::project_sources(&lib, false)?;
        let revision = diff(&lib, &target.id)?.current_revision;
        let result = restore(&lib, &target.id, &revision);
        if aliases {
            assert!(result.is_err());
            assert_eq!(transfer::project_sources(&lib, false)?, previous);
            assert_eq!(fs::read_dir(retained(&lib)?)?.count(), 0);
        } else {
            result?;
            assert_eq!(fs::read(dir.join("maps/a.json"))?, b"target");
            assert!(!other.join("maps/a.json").exists());
        }
        assert!(Recovery::load(&lib)?.is_none());
        check_root(&lib)?;
    }
    Ok(())
}
