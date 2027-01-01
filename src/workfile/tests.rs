//! Workbench format and compatibility checks.
use super::*;
use crate::{project, references, studio::Nova};

struct Temp(PathBuf);

#[test]
fn standalone_battle_keeps_builtin_sprite_despite_plan_art() -> Result<()> {
    let d = Temp::new()?;
    let lib = crate::demo::create(&d.0, true)?;
    let mut rules = battle::applied(&lib)?.unwrap();
    let path = lib.0.join("plan.json");
    let mut data: Value = serde_json::from_slice(&fs::read(&path)?)?;
    data["art"]["hero"] = json!(rules.sprite);
    fs::write(path, data.to_string())?;
    rules.sprite.clear();
    battle::save(&lib, battle::LIVE, &rules, None)?;
    assert_eq!(project::authored(&lib)?.as_ref(), Some(&rules));
    let copy = upgrade(&lib, &d)?;
    assert_eq!(inspect(&copy)?["kind"], "battle");
    assert_eq!(battle::applied(&copy)?.as_ref(), Some(&rules));
    assert_eq!(project::authored(&copy)?.as_ref(), Some(&rules));
    assert_eq!(crate::api::call(&copy, "game", &json!({}))?["active"]["rules"], json!(rules));
    assert_eq!(crate::package::build(&copy, "web", None)?["battle"], true);
    Ok(())
}

#[test]
fn publish_never_replaces_an_existing_empty_directory() -> Result<()> {
    let d = Temp::new()?;
    let a = d.0.join("stage");
    let b = d.0.join("racing editor");
    fs::create_dir(&a)?;
    fs::write(a.join(FILE), "private work")?;
    fs::create_dir(&b)?;
    assert!(transfer::publish_new(&a, &b).is_err());
    assert!(a.join(FILE).is_file() && b.is_dir() && !b.join(FILE).exists());
    Ok(())
}

#[test]
fn reserved_names_follow_the_source_volume_and_never_disappear() -> Result<()> {
    let d = Temp::new()?;
    let lib = crate::demo::station(&d.0)?;
    fs::rename(lib.0.join("web.json"), lib.0.join("renaming"))?;
    fs::rename(lib.0.join("renaming"), lib.0.join("Web.json"))?;
    if lib.0.join("web.json").is_file() {
        let copy = upgrade(&lib, &d)?;
        assert!(copy.0.join("web.json").is_file());
        assert_eq!(inspect(&copy)?["manifest"]["runtime"], "web");
        assert!(crate::portable::preview(&copy, true)?.is_file());
    } else {
        assert!(upgrade(&lib, &d).is_err());
        fs::write(lib.0.join("web.json"), "{}")?;
        assert!(upgrade(&lib, &d).is_err());
    }
    Ok(())
}

#[test]
fn null_game_falls_through_to_existing_battle_and_slots_must_be_portable() -> Result<()> {
    let d = Temp::new()?;
    let lib = crate::demo::create(&d.0, true)?;
    let path = lib.0.join("plan.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&path)?)?;
    doc["plan"]["game"] = Value::Null;
    fs::write(&path, doc.to_string())?;
    assert_eq!(inspect(&lib)?["kind"], "battle");
    let copy = upgrade(&lib, &d)?;
    assert_eq!(project::authored(&lib)?, project::authored(&copy)?);
    let path = copy.0.join(ENTRY);
    let mut entry: Value = serde_json::from_slice(&fs::read(&path)?)?;
    entry["art"]["Boss-1"] = json!("hero.png");
    fs::write(&path, entry.to_string())?;
    assert!(active(&copy).err().unwrap().to_string().contains("Boss-1"));
    Ok(())
}
impl Temp {
    fn new() -> Result<Self> {
        let dir = std::env::temp_dir().join(format!("nova-upgrade-{}", library::stamp()));
        fs::create_dir(&dir)?;
        Ok(Self(canonical(&dir)?))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn upgrade(source: &Library, dir: &Temp) -> Result<Library> {
    let (copy, report) = transfer::upgrade(source, &dir.0.join("新版 05"))?;
    assert_eq!(report, inspect(&copy)?);
    Ok(copy)
}

#[test]
fn inspect_leaves_no_files_and_rejects_broken_projects() -> Result<()> {
    let d = Temp::new()?;
    let root = &d.0;
    let missing = root.join("missing");
    assert!(command(&missing, &json!({})).is_err());
    assert!(!missing.exists());
    assert_eq!(command(root, &json!({}))?["format"], "unknown");
    assert_eq!(fs::read_dir(root)?.count(), 0);
    fs::write(root.join(design::BRIEF), "legacy")?;
    assert_eq!(command(root, &json!({"op":"inspect"}))?["format"], "legacy");
    assert_eq!(fs::read_dir(root)?.count(), 1);
    for bytes in ["{", r#"{"schemaVersion":99}"#] {
        fs::write(root.join(FILE), bytes)?;
        assert!(command(root, &json!({})).is_err());
        assert!(Library::open(root, true).is_err());
        assert_eq!(fs::read_dir(root)?.count(), 2);
    }
    Ok(())
}

#[test]
fn upgrade_preserves_scripts_and_keeps_drafts_out_of_gameplay() -> Result<()> {
    let d = Temp::new()?;
    let old = crate::demo::station(&d.0)?;
    let before = transfer::sources(&old)?;
    let copy = upgrade(&old, &d)?;
    assert_eq!(transfer::sources(&old)?, before);
    assert!(!old.0.join(FILE).exists());
    let data = inspect(&copy)?;
    assert_eq!(data["kind"], "script");
    assert_eq!(data["manifest"]["runtime"], "web");
    assert_eq!(data["draftChanged"], false);
    assert!(data["manifest"]["modules"].as_array().unwrap().contains(&json!("station")));
    let raw = fs::read_to_string(copy.0.join(ENTRY))?;
    assert!(raw.contains(SCRIPT) && !raw.contains("function frame"));
    let mut editor = Nova::new(copy.clone())?;
    let original = editor.design.playable().unwrap().game.clone();
    editor.design.replace(&copy, "新的设计稿".into(), true)?;
    design::change_dimension(&copy, "2D")?;
    assert_eq!(inspect(&copy)?["draftChanged"], true);
    assert_eq!(editor.design.playable().unwrap().game, original);
    assert!(editor.design.plan.is_none());
    assert_eq!(design::dimension(&copy), "3D");
    assert_eq!(design::draft_dimension(&copy), "2D");
    assert!(editor.build_actions().contains(&crate::package::Action::EditMaps));
    let file = copy.0.join(SCRIPT);
    let code = fs::read_to_string(&file)?;
    fs::write(&file, format!("// managed script\n{code}"))?;
    fs::write(copy.0.join("plan.json"), "{")?;
    editor.play_in_editor()?;
    let result = editor.busy.take().unwrap().0.recv_timeout(std::time::Duration::from_secs(15))??;
    let preview = fs::read(result["playPage"].as_str().unwrap())?;
    let built = crate::package::build(&copy, "web", None)?;
    assert_eq!(preview, fs::read(built["preview"].as_str().unwrap())?);
    assert!(
        fs::read_to_string(Path::new(built["folder"].as_str().unwrap()).join("game.js"))?
            .contains("managed script")
    );
    assert_eq!(inspect(&copy)?["manifest"]["projectId"], data["manifest"]["projectId"]);
    assert_eq!(transfer::sources(&old)?, before);
    fs::remove_file(&file)?;
    assert!(active(&copy).is_err() && crate::package::build(&copy, "web", None).is_err());
    Ok(())
}

#[test]
fn immutable_source_and_verified_complete_copy() -> Result<()> {
    let d = Temp::new()?;
    let lib = Library::open(&d.0.join("legacy"), false)?;
    references::add(&lib, vec![references::Source::Pixels(4, 4, vec![255; 64])])?;
    for name in [
        ".env",
        "private.key",
        "Builds/web/file.js",
        "Exports/secret.png",
        ".forge/dispatch/1.json",
        ".git/config",
        "web/nested/a.js",
        "models/hello.glb",
        "audio/clip.ogg",
        "content/story.json",
    ] {
        let path = lib.0.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, name)?;
    }
    let copy = upgrade(&lib, &d)?;
    for name in [".env", "private.key", "Builds", "Exports", ".forge/dispatch", ".git", ".forge.lock"] {
        assert!(!copy.0.join(name).exists(), "{name}");
    }
    for name in ["web/nested/a.js", "models/hello.glb", "audio/clip.ogg", "content/story.json"] {
        assert_eq!(fs::read_to_string(copy.0.join(name))?, name);
    }
    let frames = references::paths(&copy)?;
    assert_eq!(frames.len(), 1);
    assert!(frames[0].with_file_name("original.png").is_file());
    assert!(transfer::upgrade(&lib, &copy.0).is_err());
    assert!(transfer::upgrade(&lib, &lib.0.join("nested")).is_err());
    let dest = d.0.join("second");
    assert!(
        transfer::copy_sources(&copy, &dest, |_| {
            fs::write(copy.0.join(design::BRIEF), "external edit")?;
            Ok(())
        })
        .is_err()
    );
    assert!(!dest.exists());
    assert_eq!(fs::read_dir(&d.0)?.count(), 2);
    Ok(())
}

#[test]
fn stale_battle_files_stay_stale_after_copy_until_edited() -> Result<()> {
    let d = Temp::new()?;
    let lib = Library::open(&d.0.join("old"), false)?;
    let rules = project::duel("first");
    battle::save(&lib, battle::DRAFT, &rules, None)?;
    battle::save(&lib, battle::LIVE, &rules, None)?;
    let mut studio = Nova::new(lib.clone())?;
    studio.design.replace(&lib, "second".into(), false)?;
    studio.local_plan(3)?;
    let expected = project::authored(&lib)?.unwrap();
    assert_ne!(rules, expected);
    let copy = upgrade(&lib, &d)?;
    assert_eq!(project::authored(&copy)?, Some(expected.clone()));
    assert!(battle::applied(&copy)?.is_none());
    assert!(crate::package::build(&copy, "web", None).is_err());
    battle::save(&copy, battle::DRAFT, &rules, Some(&expected))?;
    assert_eq!(project::authored(&copy)?, Some(rules.clone()));
    battle::save(&copy, battle::LIVE, &rules, Some(&rules))?;
    assert_eq!(battle::applied(&copy)?, Some(rules));
    Ok(())
}

#[test]
fn upgrades_cannot_overwrite_or_redirect_files() -> Result<()> {
    let d = Temp::new()?;
    let lib = crate::demo::station(&d.0)?;
    fs::create_dir(lib.0.join("scripts"))?;
    fs::write(lib.0.join(SCRIPT), "user file")?;
    assert!(upgrade(&lib, &d).is_err());
    assert_eq!(fs::read_to_string(lib.0.join(SCRIPT))?, "user file");
    fs::remove_file(lib.0.join(SCRIPT))?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&d.0, lib.0.join("web/link"))?;
        assert!(upgrade(&lib, &d).is_err());
        fs::remove_file(lib.0.join("web/link"))?;
    }
    let copy = upgrade(&lib, &d)?;
    let original = inspect(&copy)?["manifest"].clone();
    for (key, value) in [
        ("entry", json!("../game.json")),
        ("targets", json!(["web", "web"])),
        ("projectId", json!("../abc")),
        ("saveVersion", json!(0)),
        ("schemaVersion", json!(2)),
    ] {
        let mut edited = original.clone();
        edited[key] = value;
        fs::write(copy.0.join(FILE), edited.to_string())?;
        assert!(Library::open(&copy.0, true).is_err(), "{key}");
        assert!(!copy.0.join(".forge.lock").exists());
    }
    fs::write(copy.0.join(FILE), original.to_string())?;
    let mut body: Value = serde_json::from_slice(&fs::read(copy.0.join(ENTRY))?)?;
    body["game"]["script"] = json!("../web/demo.js");
    fs::write(copy.0.join(ENTRY), body.to_string())?;
    assert!(inspect(&copy).is_err());
    Ok(())
}

#[test]
fn damaged_battle_cannot_leave_a_published_directory() -> Result<()> {
    let d = Temp::new()?;
    let lib = Library::open(&d.0.join("old"), false)?;
    let mut studio = Nova::new(lib.clone())?;
    studio.design.replace(&lib, "test".into(), false)?;
    studio.local_plan(3)?;
    fs::write(lib.0.join(battle::DRAFT), "{")?;
    let dest = d.0.join("upgraded");
    let request = json!({"op":"upgrade","destination":dest});
    assert!(command(&lib.0, &request).is_err());
    assert!(!dest.exists());
    assert_eq!(fs::read_dir(&d.0)?.count(), 1);
    fs::remove_file(lib.0.join(battle::DRAFT))?;
    let result = command(&lib.0, &request)?;
    assert_eq!(result["project"], json!(dest));
    assert_eq!(result["kind"], "battle");
    Ok(())
}

#[test]
fn only_recognized_projects_and_complete_web_dependencies_can_be_copied() -> Result<()> {
    let tmp = Temp::new()?;
    let bad = Library::at(tmp.0.join("notes"));
    fs::create_dir(&bad.0)?;
    fs::write(bad.0.join("notes.txt"), "unrelated")?;
    let dest = tmp.0.join("copy");
    assert_eq!(inspect(&bad)?["format"], "unknown");
    assert!(manage::copy(&bad, &dest, "backup", None).is_err());
    assert!(!dest.exists() && !bad.0.join(".forge").exists());
    let lib = Library::at(tmp.0.join("bunker"));
    manage::create(&lib.0, "station", None)?;
    let web = lib.0.join("web.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&web)?)?;
    for (key, folder, name) in [("scripts", "web", "scene.js"), ("content", "content", "camp.json")] {
        let excluded = lib.0.join(folder).join("Builds");
        fs::create_dir(&excluded)?;
        let file = lib.0.join(folder).join(name);
        let moved = excluded.join(name);
        fs::rename(&file, &moved)?;
        doc[key][0] = json!(format!("Builds/{name}"));
        fs::write(&web, doc.to_string())?;
        assert!(crate::portable::has_content(&lib)?);
        for op in ["backup", "duplicate"] {
            let err = manage::copy(&lib, &dest, op, None).unwrap_err();
            assert!(format!("{err:#}").contains(name) && !dest.exists(), "{err:#}");
        }
        fs::rename(&moved, &file)?;
        doc[key][0] = json!(name);
    }
    Ok(())
}

#[test]
fn open_and_rename_refuse_a_busy_project_and_its_same_id_replacement() -> Result<()> {
    let tmp = Temp::new()?;
    let lib = Library::at(tmp.0.join("A"));
    let backup = tmp.0.join("B");
    let report = manage::create(&lib.0, "blank", Some("A"))?;
    let id = report["manifest"]["projectId"].as_str();
    let folder = directory_id(&lib.0)?;
    manage::copy(&lib, &backup, "backup", None)?;
    let locked = lib.lock()?;
    std::thread::scope(|scope| -> Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        let source = &lib;
        let key = &folder;
        scope.spawn(move || {
            let refused = Library::existing(&source.0, key, id).is_err()
                && manage::rename(source, "new name", id, Some(key)).is_err();
            let _ = tx.send(refused);
        });
        let result = rx.recv_timeout(std::time::Duration::from_secs(5));
        drop(locked);
        assert!(result?, "A busy project must be refused immediately");
        Ok(())
    })?;
    fs::rename(&lib.0, tmp.0.join("moved"))?;
    fs::rename(&backup, &lib.0)?;
    assert_ne!(directory_id(&lib.0)?, folder);
    assert_eq!(inspect(&lib)?["manifest"], report["manifest"]);
    assert!(Library::existing(&lib.0, &folder, id).is_err());
    assert!(manage::rename(&lib, "new name", id, Some(&folder)).is_err());
    assert_eq!(inspect(&lib)?["manifest"], report["manifest"]);
    assert!(!lib.0.join(".forge.lock").exists());
    let current = directory_id(&lib.0)?;
    assert!(Library::existing(&lib.0, &current, Some("replaced")).is_err());
    assert!(Library::existing(&lib.0, &current, id).is_ok());
    Ok(())
}
