//! End-to-end export checks use fresh workbench projects.

use super::*;

fn project(template: &str) -> Result<(stage::Folder, Library)> {
    let parent = stage::Folder::create(
        canonical(&std::env::temp_dir())?.join(format!("nova-test-{}", library::stamp())),
    )?;
    let path = parent.path.join("export test");
    manage::create(&path, template, None)?;
    Ok((parent, Library::open(&path, false)?))
}
fn target<'a>(r: &'a Preflight, k: &str) -> &'a Target {
    r.targets.iter().find(|t| t.target == k).unwrap()
}

#[test]
fn preflight_has_no_side_effects_and_separates_host_from_web() -> Result<()> {
    let (_tmp, lib) = project("station")?;
    let before = transfer::sources(&lib)?;
    let report = preflight(&lib)?;
    assert_eq!(report.targets.len(), 8);
    assert!(target(&report, "web").ready && target(&report, HOST).ready);
    assert!(report.targets.iter().all(|t| !t.ready || t.target == "web" || t.target == HOST));
    assert_eq!(before, transfer::sources(&lib)?);
    assert!(history(&lib)?.items.is_empty() && !lib.0.join("Builds").exists());
    // No user-supplied code runs at inspection, even a script that throws.
    fs::write(lib.0.join(SCRIPT), "throw new Error('preflight must not run me')")?;
    assert!(target(&preflight(&lib)?, "web").ready);
    assert!(package::build(&lib, "web", None).is_err());
    assert!(!lib.0.join("Builds").exists());
    fs::remove_file(lib.0.join("content/bunker.json"))?;
    let missing = preflight(&lib)?;
    assert!(!target(&missing, "web").ready && target(&missing, HOST).ready);
    assert!(target(&missing, "web").problem.as_deref().unwrap().contains("bunker.json"));
    Ok(())
}

#[test]
fn empty_survival_and_unapplied_battles_have_specific_targets() -> Result<()> {
    let (_tmp, lib) = project("blank")?;
    assert!(preflight(&lib)?.targets.iter().all(|t| !t.ready));
    let (_tmp, lib) = project("survival")?;
    assert_eq!(
        preflight(&lib)?.targets.iter().filter(|t| t.ready).map(|t| t.target).collect::<Vec<_>>(),
        [HOST]
    );
    let (_tmp, lib) = project("2D")?;
    let before = battle::current(&lib)?;
    let mut new = before.clone();
    new.hp += 1;
    battle::save(&lib, battle::DRAFT, &new, Some(&before))?;
    assert!(preflight(&lib)?.targets.iter().all(|t| !t.ready));
    battle::save(&lib, battle::LIVE, &new, Some(&new))?;
    assert!(target(&preflight(&lib)?, "web").ready);
    Ok(())
}

#[test]
fn static_preflight_checks_branch_reachability_and_solvable_boards() -> Result<()> {
    let (_tmp, lib) = project("blank")?;
    let file = lib.0.join(ENTRY);
    let mut entry: Value = serde_json::from_slice(&fs::read(&file)?)?;
    for (game, valid) in [
        (json!({"kind":"story","scenes":[]}), false),
        (
            json!({"kind":"story","scenes":[
                {"title":"Station","text":"End of shift","choices":[{"label":"Go","to":1},{"label":"Stay","to":2}]},
                {"title":"Home","text":"Safe","choices":[],"win":true},
                {"title":"Night","text":"Stranded","choices":[]}
            ]}),
            true,
        ),
        (json!({"kind":"world","mode":"collect","hero":"A","item":"X","map":[],"limit":20}), false),
        (
            json!({"kind":"world","mode":"collect","hero":"A","item":"X","map":["#####","#@*E#","#####"],"limit":1}),
            false,
        ),
        (
            json!({"kind":"world","mode":"collect","hero":"A","item":"X","map":["#####","#@*E#","#####"],"limit":2}),
            true,
        ),
    ] {
        entry["game"] = game;
        fs::write(&file, serde_json::to_vec(&entry)?)?;
        let report = preflight(&lib)?;
        assert_eq!(target(&report, HOST).ready, valid, "{entry}");
        if !valid {
            let error = package::build(&lib, HOST, None).unwrap_err();
            assert_eq!(error.to_string(), *target(&report, HOST).problem.as_ref().unwrap());
        }
        assert!(!lib.0.join("Builds").exists());
    }
    Ok(())
}

#[test]
fn excluded_web_dependencies_and_invalid_output_paths_are_rejected_up_front() -> Result<()> {
    let (_tmp, lib) = project("station")?;
    let file = lib.0.join("web.json");
    let original = fs::read(&file)?;
    for (key, dir) in [("scripts", "web"), ("content", "content")] {
        let mut config: Value = serde_json::from_slice(&original)?;
        let name = config[key][0].as_str().unwrap();
        let missing = format!("node_modules/{name}");
        fs::create_dir(lib.0.join(dir).join("node_modules"))?;
        fs::copy(lib.0.join(dir).join(name), lib.0.join(dir).join(&missing))?;
        config[key][0] = json!(missing);
        fs::write(&file, serde_json::to_vec(&config)?)?;
        let report = preflight(&lib)?;
        assert!(target(&report, HOST).ready);
        assert!(target(&report, "web").problem.as_deref().unwrap().contains(&missing));
        assert!(!lib.0.join("Builds").exists());
    }
    fs::write(&file, original)?;
    let builds = lib.0.join("Builds");
    fs::write(&builds, "keep this file")?;
    let report = preflight(&lib)?;
    assert!(report.targets.iter().all(|t| !t.ready));
    assert!(target(&report, "web").problem.as_deref().unwrap().contains("Builds"));
    assert_eq!(fs::read_to_string(&builds)?, "keep this file");
    Ok(())
}

#[test]
fn identity_and_revision_must_still_match_when_publishing() -> Result<()> {
    let (tmp, lib) = project("station")?;
    let report = preflight(&lib)?;
    let selection = target(&report, "web");
    let stage = stage::Stage::copy(&lib, &report)?;
    assert!(!stage.lib.0.join(".forge").exists());
    let mut info = package::assemble(&stage.lib, "web", None, None)?;
    fs::write(lib.0.join("game.md"), "changed")?;
    assert!(output::publish(&lib, &report, selection, &stage.lib.0, &mut info).is_err());
    assert!(
        export(&lib, "web", Options { expected_revision: Some(&report.revision), ..Default::default() })
            .is_err()
    );
    assert!(export(&lib, "web", Options { project_id: Some("other"), ..Default::default() }).is_err());
    assert!(history(&lib)?.items.is_empty());
    assert_eq!(fs::read_dir(lib.0.join("Builds"))?.count(), 0);
    let old = tmp.path.join("moved");
    fs::rename(&lib.0, &old)?;
    manage::copy(&Library::open(&old, false)?, &lib.0, "backup", None)?;
    assert!(package::build(&lib, "web", None).is_err());
    assert!(!lib.0.join("Builds").exists());
    Ok(())
}

#[test]
fn reproducible_bundle_and_separate_builds_with_checked_history() -> Result<()> {
    let (tmp, lib) = project("station")?;
    let report = preflight(&lib)?;
    fs::write(lib.0.join(".forge/secret.txt"), b"secret")?;
    let one =
        export(&lib, "web", Options { expected_revision: Some(&report.revision), ..Default::default() })?;
    let two = package::build(&lib, "web", None)?;
    let path = Path::new(one["path"].as_str().unwrap());
    assert_ne!(one["path"], two["path"]);
    assert_eq!(one["bundle"], two["bundle"]);
    assert_eq!(one["build"]["sourceHash"], report.source_hash);
    assert_eq!(one["build"]["sha256"], digest(&fs::read(path)?));
    assert_eq!(one["build"]["bytes"], path.metadata()?.len());
    assert_eq!(transfer::project_sources(&lib, false)?, report.files);
    for key in ["folder", "preview", "mapEditor"] {
        let file = Path::new(one[key].as_str().unwrap());
        assert!(file.exists() && file.parent() == path.parent());
    }
    let history: History = history(&lib)?;
    assert_eq!(history.items.len(), 2);
    let record: Build = serde_json::from_value(one["build"].clone())?;
    assert_eq!(verify(&lib, &record.id, Some(&record))?, path);
    let mut bad = record.clone();
    bad.artifact = "other.zip".into();
    assert!(verify(&lib, &record.id, Some(&bad)).is_err());
    assert!(verify(&lib, "../work", None).is_err());
    fs::write(path, "modified")?;
    assert!(verify(&lib, &record.id, None).is_err());
    verify(&lib, two["build"]["id"].as_str().unwrap(), None)?;
    let dest = tmp.path.join("copy");
    manage::copy(&lib, &dest, "duplicate", None)?;
    let copy = Library::open(&dest, false)?;
    assert_ne!(package::bundle_id(&copy, "test")?, one["bundle"]);
    assert!(!dest.join("Builds").exists());
    Ok(())
}

#[test]
fn user_names_are_character_limited_and_flags_are_rechecked() -> Result<()> {
    let (_tmp, lib) = project("station")?;
    let title = "汉字".repeat(60);
    let mut meta = manifest(&lib)?.unwrap();
    meta.version = "2.7.4-rc.2+trial".into();
    meta.targets = vec!["web".into()];
    fs::write(lib.0.join(FILE), serde_json::to_vec(&meta)?)?;
    let check = preflight(&lib)?;
    assert!(!target(&check, HOST).enabled);
    assert!(package::build(&lib, HOST, None).is_err());
    let one = package::build(&lib, "web", Some(&title))?;
    assert_eq!(one["name"], title);
    assert_eq!(one["build"]["version"], meta.version);
    assert_eq!(package::apple_version(&meta.version), "2.7.4");
    assert!(package::build(&lib, "web", Some(&format!("{title}1"))).is_err());
    assert_eq!(history(&lib)?.items.len(), 1);
    Ok(())
}

#[test]
fn an_existing_build_cannot_be_replaced_by_a_second_publish() -> Result<()> {
    let (tmp, lib) = project("station")?;
    let one = package::build(&lib, "web", None)?;
    let dest = Path::new(one["path"].as_str().unwrap()).parent().unwrap();
    let stage = stage::Folder::create(tmp.path.join("second"))?;
    fs::write(stage.path.join("build.json"), b"second build")?;
    assert!(stage.publish(dest).is_err());
    assert!(!tmp.path.join("second").exists());
    verify(&lib, one["build"]["id"].as_str().unwrap(), None)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn linked_build_roots_and_outputs_are_never_followed() -> Result<()> {
    use std::os::unix::fs::symlink;
    let (tmp, lib) = project("station")?;
    let foreign = tmp.path.join("foreign");
    fs::create_dir(&foreign)?;
    let builds = lib.0.join("Builds");
    symlink(&foreign, &builds)?;
    assert!(package::build(&lib, "web", None).is_err());
    assert!(history(&lib).is_err());
    assert_eq!(fs::read_dir(&foreign)?.count(), 0);
    fs::remove_file(&builds)?;
    let one = package::build(&lib, "web", None)?;
    let path = Path::new(one["path"].as_str().unwrap());
    let other = foreign.join("old.zip");
    fs::rename(path, &other)?;
    symlink(&other, path)?;
    assert!(verify(&lib, one["build"]["id"].as_str().unwrap(), None).is_err());
    let mut data = one.clone();
    data["build"]["artifact"] = json!("../../foreign/old.zip");
    fs::write(path.parent().unwrap().join("build.json"), serde_json::to_vec(&data)?)?;
    assert_eq!(history(&lib)?.unreadable, 1);
    Ok(())
}
