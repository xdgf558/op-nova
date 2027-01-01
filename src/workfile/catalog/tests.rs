use super::*;

struct Sandbox(PathBuf);
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn example(template: &str) -> Result<(Sandbox, Library)> {
    let root = std::env::temp_dir().join(format!("nova-index-{}", library::stamp()));
    fs::create_dir(&root)?;
    let dir = Sandbox(canonical(&root)?);
    let lib = Library::at(dir.0.join("工作站"));
    manage::create(&lib.0, template, None)?;
    Ok((dir, lib))
}
fn item<'a>(c: &'a Catalog, path: &str) -> &'a Resource {
    c.files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("missing {path}"))
}
#[test]
fn references_are_bidirectional_and_private_files_are_excluded() -> Result<()> {
    let (_tmp, lib) = example("station")?;
    for path in [
        "Builds/build-only.js",
        ".forge/proposals/private.json",
        "node_modules/dep.js",
        "web/.env.js",
        ".forge/Preview.html",
        "src/keys.json",
        "src/node_modules/code.js",
    ] {
        let file = lib.0.join(path);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, "do not publish")?;
    }
    fs::write(lib.0.join("src/logic.js"), "const n = 7")?;
    let start = transfer::sources(&lib)?;
    let c = scan(&lib)?;
    assert!(c.modules.contains(&Module::Station) && c.modules.contains(&Module::Script));
    assert!(!c.modules.contains(&Module::Battle));
    assert!(!c.issues.iter().any(|i| i.level == "error"), "{:?}", c.issues);
    assert_eq!(start, transfer::sources(&lib)?);
    assert_eq!(item(&c, "src/logic.js").kind, Kind::Script);
    let data = serde_json::to_string(&c)?;
    for name in [
        "build-only.js",
        "private.json",
        "dep.js",
        ".env.js",
        "Preview.html",
        "keys.json",
        "code.js",
        "const n = 7",
    ] {
        assert!(!data.contains(name), "{name}");
    }
    assert!(!data.contains(lib.0.to_str().unwrap()));
    for (from, to) in [
        (FILE, ENTRY),
        (ENTRY, SCRIPT),
        ("web.json", "web/demo.js"),
        ("web.json", "content/camp.json"),
        ("content/camp.json", "content/bunker.json"),
        ("content/bunker.json", "content/camp.json"),
    ] {
        assert!(item(&c, from).dependencies.iter().any(|r| r.path == to), "{from} → {to}");
        assert!(item(&c, to).used_by.iter().any(|r| r.path == from), "{to} ← {from}");
    }
    assert_eq!(c.files.iter().map(|r| r.bytes).sum::<u64>(), c.total_bytes);
    Ok(())
}

#[test]
fn stable_identity_at_a_path_but_separate_revisions_and_projects() -> Result<()> {
    let (tmp, lib) = example("station")?;
    let before = scan(&lib)?;
    fs::write(lib.0.join(SCRIPT), "throw Error('must never run'); function frame() {}")?;
    let now = scan(&lib)?;
    assert_eq!(item(&now, SCRIPT).id, item(&before, SCRIPT).id);
    assert_ne!(item(&now, SCRIPT).revision, item(&before, SCRIPT).revision);
    assert_eq!(serde_json::to_value(&now)?, serde_json::to_value(scan(&lib)?)?);
    for op in ["backup", "duplicate"] {
        let copy = Library::at(tmp.0.join(op));
        manage::copy(&lib, &copy.0, op, None)?;
        let c = scan(&copy)?;
        assert_eq!(item(&c, SCRIPT).id == item(&now, SCRIPT).id, op == "backup");
    }
    Ok(())
}
#[test]
fn literal_references_do_not_execute_code_or_turn_dynamic_names_into_errors() -> Result<()> {
    let (_tmp, lib) = example("station")?;
    for file in ["textures/hull.png", "models/lift.glb", "audio/lift.ogg"] {
        let path = lib.0.join(file);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, b"test only")?;
    }
    fs::write(
        lib.0.join(SCRIPT),
        br#"
        // g.model("comment")
        /* g.bgm('alsoComment') */
        const a = "g.sprite('inString')";
        g.sprite('hull',x,y); g.model("lift",x,y); g.sfx('lift');
        g.bgm(variable); g.model('fake' + key); g.sprite('optional');
        g.bgm(); g.sfx('shot'); g.sfx('unknown');
        throw Error("this is a static test");"#,
    )?;
    let c = scan(&lib)?;
    assert_eq!(item(&c, SCRIPT).dependencies.len(), 3);
    assert!(c.issues.iter().any(|i| i.code == "dynamic"));
    assert!(c.issues.iter().any(|i| i.code == "unresolvedLiteral" && i.detail == "optional"));
    assert!(c.issues.iter().any(|i| i.code == "unresolvedLiteral" && i.detail == "unknown"));
    assert!(!c.issues.iter().any(|i| i.detail == "shot"));
    assert!(!c.issues.iter().any(|i| i.level == "error"
        || ["fake", "inString", "comment", "alsoComment"].contains(&i.detail.as_str())));
    fs::write(lib.0.join("textures/hull.webp"), b"another")?;
    assert!(scan(&lib)?.issues.iter().any(|i| i.code == "ambiguous"));
    Ok(())
}

#[test]
fn missing_declared_files_and_corrupt_data_are_actionable() -> Result<()> {
    let (_tmp, lib) = example("station")?;
    let web = lib.0.join("web.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&web)?)?;
    config["preload"] = json!({"images":["never"]});
    fs::write(&web, config.to_string())?;
    fs::remove_file(lib.0.join("web/scene.js"))?;
    fs::remove_file(lib.0.join(SCRIPT))?;
    let mut meta = manifest(&lib)?.unwrap();
    meta.modules.push("external_binary".into());
    fs::write(lib.0.join(FILE), serde_json::to_vec(&meta)?)?;
    let c = scan(&lib)?;
    for (code, details) in [
        ("missing", SCRIPT),
        ("missing", "web/scene.js"),
        ("preload", "images.never"),
        ("unknownModule", "external_binary"),
    ] {
        assert!(c.issues.iter().any(|i| i.code == code && i.detail == details), "{code} {details}");
    }
    assert!(!c.modules.contains(&Module::Station));
    for (from, to) in
        [("content/camp.json", "content/bunker.json"), ("content/bunker.json", "content/camp.json")]
    {
        assert!(item(&c, from).dependencies.iter().any(|r| r.path == to), "{from} → {to}");
        assert!(item(&c, to).used_by.iter().any(|r| r.path == from), "{to} ← {from}");
    }
    fs::write(lib.0.join("web/scene.js"), "")?;
    fs::write(lib.0.join("content/camp.json"), "{")?;
    fs::create_dir(lib.0.join("textures"))?;
    fs::write(lib.0.join("textures/ship.png"), "test")?;
    fs::write(lib.0.join("web/scene.js"), "g.sprite('ship',0,0)")?;
    assert!(item(&scan(&lib)?, "web/scene.js").dependencies.iter().any(|r| r.path == "textures/ship.png"));
    assert!(scan(&lib)?.issues.iter().any(|i| i.code == "invalid" && i.detail.contains("camp.json")));
    Ok(())
}

#[test]
fn battle_and_survival_routes_follow_the_project() -> Result<()> {
    for template in ["2D", "3D", "survival", "blank"] {
        let (_tmp, lib) = example(template)?;
        let c = scan(&lib)?;
        assert!(!c.issues.iter().any(|i| i.level == "error"), "{template}: {:?}", c.issues);
        assert_eq!(c.modules.contains(&Module::Survival), template == "survival");
        if template == "2D" || template == "3D" {
            assert!(c.modules.contains(&Module::Battle));
            assert!(!item(&c, battle::LIVE).dependencies.is_empty());
        }
    }
    Ok(())
}
