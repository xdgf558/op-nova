use super::*;
use crate::program::{Machine, Program};
use std::time::Duration;

struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("nova-runtime-{}", library::stamp())))
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn preview(project: &str, version: u32) -> Profile {
    Profile::Preview(Identity { project_id: project.into(), save_version: version })
}
#[test]
fn stores_separate_players_releases_and_format_versions() -> Result<()> {
    let tmp = Sandbox::new();
    for profile in [Profile::Probe, Profile::Legacy] {
        let mut store = Store::new(&profile, &tmp.0);
        assert!(store.save("x".into(), "temporary".into()));
        assert!(!tmp.0.exists());
        assert!(Store::new(&profile, &tmp.0).load("x").is_none());
    }
    let a = preview("Game", 1);
    let mut store = Store::new(&a, &tmp.0);
    for key in ["__proto__", "../save", "C:\\name", "角色槽位"] {
        assert!(store.save(key.to_owned(), "value".into()));
        assert_eq!(Store::new(&a, &tmp.0).load(key).as_deref(), Some("value"));
    }
    assert_eq!(fs::read_dir(&tmp.0)?.count(), 1);
    for b in [preview("game", 1), preview("Game", 2), Profile::Release(a.identity().unwrap().clone())] {
        let mut second = Store::new(&b, &tmp.0);
        assert!(second.load("../save").is_none());
        assert!(second.save("../save".into(), "other".into()));
        assert_eq!(Store::new(&a, &tmp.0).load("../save").as_deref(), Some("value"));
    }
    for bad in [preview("bad/../name", 1), preview("x", 0)] {
        let mut store = Store::new(&bad, &tmp.0);
        assert!(!store.save("x".into(), "invalid".into()));
    }
    Ok(())
}

#[test]
fn damaged_changed_and_locked_saves_are_not_overwritten() -> Result<()> {
    let tmp = Sandbox::new();
    let profile = preview("Game", 1);
    let mut a = Store::new(&profile, &tmp.0);
    let mut b = Store::new(&profile, &tmp.0);
    assert!(a.save("progress".into(), "good".into()));
    let path = a.disk.as_ref().unwrap().file.clone();
    assert!(!b.save("progress".into(), "stale".into()));
    let original = fs::read(&path)?;
    let lock = fs::OpenOptions::new().write(true).open(path.with_extension("lock"))?;
    lock.lock()?;
    assert!(!a.save("progress".into(), "lock".into()));
    assert_eq!(fs::read(&path)?, original);
    drop(lock);
    assert!(a.save("progress".into(), "retry".into()));
    for damaged in [b"{".as_slice(), br#"{"x":1}"#, br#"{"":"bad"}"#] {
        fs::write(&path, damaged)?;
        let mut store = Store::new(&profile, &tmp.0);
        assert!(store.disk.is_none());
        assert!(!store.save("progress".into(), "transient".into()));
        assert_eq!(store.load("progress").as_deref(), Some("transient"));
        assert_eq!(fs::read(&path)?, damaged);
    }
    fs::File::create(&path)?.set_len(TOTAL_LIMIT as u64 + 1)?;
    assert!(Store::new(&profile, &tmp.0).disk.is_none());
    #[cfg(unix)]
    {
        let external = tmp.0.join("unrelated");
        fs::write(&external, "{}")?;
        fs::remove_file(&path)?;
        std::os::unix::fs::symlink(&external, &path)?;
        assert!(Store::new(&profile, &tmp.0).disk.is_none());
        assert!(!a.save("progress".into(), "forbidden".into()));
        assert_eq!(fs::read_to_string(external)?, "{}");
    }
    Ok(())
}

#[test]
fn storage_is_bounded_and_an_oversized_update_keeps_the_last_value() {
    let tmp = Sandbox::new();
    let profile = preview("tiny", 1);
    let mut store = Store::new(&profile, &tmp.0);
    assert!(!store.save(" ".into(), "empty".into()));
    assert!(!store.save("x".repeat(129), "large".into()));
    assert!(!store.save("x".into(), "x".repeat(256 * 1024 + 1)));
    assert!(store.save("x".into(), "old".into()));
    assert!(!store.save("x".into(), "\0".repeat(256 * 1024)));
    assert_eq!(store.load("x").as_deref(), Some("old"));
    for _ in 0..20 {
        store.save("x".into(), "ok".into());
    }
    assert!(!store.save("x".into(), "rate".into()));
    store.since -= Duration::from_secs(2);
    assert!(store.save("x".into(), "now".into()));
    for i in 1..SLOT_LIMIT {
        store.slots.insert(i.to_string(), String::new());
    }
    assert!(!store.save("overflow".into(), String::new()));
}
fn in_test_home(test: &str) -> Result<bool> {
    if std::env::var_os("NOVA_RUNTIME_FIXTURE").is_none() {
        let tmp = Sandbox::new();
        let out = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", test, "--nocapture"])
            .env("NOVA_RUNTIME_FIXTURE", &tmp.0)
            .env("OP_NOVA_HOME", &tmp.0)
            .output()?;
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
        return Ok(false);
    }
    assert_eq!(std::env::var_os("NOVA_RUNTIME_FIXTURE").unwrap(), crate::tools::support().as_os_str());
    Ok(true)
}

#[test]
fn quickjs_supports_scoped_persistent_saves_without_probe_effects() -> Result<()> {
    if !in_test_home("runtime::tests::quickjs_supports_scoped_persistent_saves_without_probe_effects")? {
        return Ok(());
    }
    let root = crate::tools::support();
    let spec = Program {
        portrait: false,
        goal: "Collect".into(),
        controls: "Space".into(),
        systems: vec!["Time".into()],
        code: r#"
      function frame(dt,i,g){
        if(!Object.isFrozen(g.capabilities)||g.capabilities.host!=="native")throw Error("capabilities");
        const before=g.load("__proto__");
        if(before!==null && typeof before!=="string")throw Error("unexpected load value");
        let n=before?JSON.parse(before).n:0;
        const good=g.save("__proto__",{n:n+1});
        g.text([g.capabilities.mode,g.capabilities.persistentSaves,good,n].join("/"),1,1);
      }
    "#
        .into(),
    };
    spec.probe()?;
    assert_eq!(spec.dimension()?, "2D");
    let frame = |profile| -> Result<String> {
        let roles = BTreeMap::from([("__NOVA_PROGRAM__".into(), "role.png".into())]);
        let m = Machine::play(&spec, &roles, profile, None)?;
        Ok(m.commands[0][1].as_str().unwrap().into())
    };
    let a = preview("game", 1);
    let release = Profile::Release(a.identity().unwrap().clone());
    assert_eq!(frame(Profile::Legacy)?, "legacy/false/true/0");
    assert!(!root.exists());
    assert_eq!(frame(a.clone())?, "preview/true/true/0");
    assert_eq!(frame(a.clone())?, "preview/true/true/1");
    assert_eq!(frame(release.clone())?, "release/true/true/0");
    spec.probe()?;
    assert_eq!(frame(release)?, "release/true/true/1");
    assert_eq!(frame(a)?, "preview/true/true/2");
    Ok(())
}

#[test]
fn harbor_script_survives_reopen_and_plays_both_endings() -> Result<()> {
    use crate::{i18n, play::Game, workfile::manage};
    if !in_test_home("runtime::tests::harbor_script_survives_reopen_and_plays_both_endings")? {
        return Ok(());
    }
    let root = crate::tools::support();
    fs::create_dir_all(&root)?;
    i18n::select(i18n::Language::English)?;
    let path = root.join("Harbor");
    let report = manage::create(&path, "harbor", None)?;
    assert_eq!(report["kind"], "script");
    assert_eq!(report["draftChanged"], false);
    assert!(!path.join("plan.json").exists());
    let lib = library::Library::open(&path, false)?;
    let active = workfile::active(&lib)?.unwrap();
    let identity = Identity::from(&active.meta);
    let preview = Profile::Preview(identity.clone());
    let release = Profile::Release(identity);
    let Some(Game::Script { mut program }) = active.plan.game else { panic!("Missing game") };
    assert_eq!(program.dimension()?, "2D");
    program.probe()?;
    let has = |m: &Machine, text: &str| m.commands.iter().any(|c| c[0] == "text" && c[1] == text);
    let press = |m: &mut Machine, key: &str| {
        m.input.key(key, true);
        m.input.key(key, false);
        m.step(1. / 60.)
    };
    let start =
        |spec: &Program, profile: &Profile| Machine::play(spec, &BTreeMap::new(), profile.clone(), None);
    let mut m = start(&program, &preview)?;
    assert!(has(&m, "Harbor Shift"));
    m.input.mx = 1120.;
    m.input.my = 270.;
    m.input.click = true;
    m.step(1. / 60.)?;
    assert!(has(&m, "12 / 90") && has(&m, "Shipped"));
    press(&mut m, "u")?;
    assert!(has(&m, "0 / 90"));
    for key in ["l", "q", "1", "1", "2", "2", "2", "3", "3", "w", "right"] {
        press(&mut m, key)?;
    }
    assert!(has(&m, "32 / 90"));
    drop(m);
    program.portrait = true;
    let mut m = start(&program, &preview)?;
    assert!(has(&m, "潮汐港") && has(&m, "2 / 2") && has(&m, "32 / 90"));
    for key in ["q", "w", "e"] {
        press(&mut m, key)?;
    }
    let win = m.end.as_ref().unwrap();
    assert!(win.won && win.message == "113 / 90  ·  最高 113" && win.language.as_deref() == Some("zh"));
    let mut next = start(&program, &preview)?;
    assert!(has(&next, "0 / 90") && has(&next, "最高  113"));
    // Another window starts a shift after the original one successfully
    // saved its result but before the player clicked Play again.
    press(&mut next, "q")?;
    let newer = Store::new(&preview, &root).load("harbor").unwrap();
    m.restart(&program, &BTreeMap::new(), None)?;
    assert!(has(&m, "0 / 90") && has(&m, "最高  113") && has(&m, "剩余行动  12"));
    press(&mut m, "2")?;
    assert!(has(&m, "本局未保存") && has(&m, "剩余行动  11"));
    assert_eq!(Store::new(&preview, &root).load("harbor").unwrap(), newer);
    let mut other = start(&program, &release)?;
    assert!(has(&other, "Harbor Shift") && has(&other, "Best  0"));
    for _ in 0..12 {
        press(&mut other, "1")?;
    }
    let loss = other.end.unwrap();
    assert!(!loss.won && loss.message == "0 / 90  ·  Best 0" && loss.language.as_deref() == Some("en"));
    // A second window changes the save before the first one finishes.
    // The first window can replay without loading or replacing those bytes.
    let mut first = start(&program, &release)?;
    press(&mut first, "l")?;
    for _ in 0..11 {
        press(&mut first, "1")?;
    }
    let mut second = start(&program, &release)?;
    assert!(has(&second, "剩余行动  1"));
    press(&mut second, "m")?;
    let latest = Store::new(&release, &root).load("harbor").unwrap();
    press(&mut first, "2")?;
    assert_eq!(first.end.as_ref().unwrap().restart, Some(crate::program::Restart::Session));
    first.restart(&program, &BTreeMap::new(), None)?;
    let mut next = first;
    assert!(has(&next, "剩余行动  12") && has(&next, "本局未保存"));
    press(&mut next, "q")?;
    assert!(has(&next, "12 / 90"));
    for _ in 0..11 {
        press(&mut next, "2")?;
    }
    assert_eq!(next.end.as_ref().unwrap().restart, Some(crate::program::Restart::Session));
    next.restart(&program, &BTreeMap::new(), None)?;
    assert!(has(&next, "剩余行动  12") && has(&next, "0 / 90"));
    assert_eq!(Store::new(&release, &root).load("harbor").unwrap(), latest);
    let mut slots = Store::new(&release, &root);
    assert!(slots.save("harbor".into(), "{invalid".into()));
    let mut bad = start(&program, &release)?;
    press(&mut bad, "q")?;
    assert!(has(&bad, "Old save kept · Session only"));
    assert_eq!(Store::new(&release, &root).load("harbor").as_deref(), Some("{invalid"));
    Ok(())
}
