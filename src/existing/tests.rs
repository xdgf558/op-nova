use super::change::Copies;
use super::*;

#[test]
fn requests_to_inspect_stay_local() {
    for s in [
        "帮我检查一下目前这个游戏的开发情况,先不要开工",
        "先不要开工",
        "只检查游戏",
        "Check project progress",
        "Review project status (read only)",
    ] {
        assert!(inspection(s));
    }
    for s in [
        "给战斗界面添加开发进度条",
        "Add checkpoints to the map",
        "请修改敌人的血量，不要修改其他文件",
        "Fix movement, do not change combat",
    ] {
        assert!(!inspection(s))
    }
}
use crate::{
    i18n::{self, Language},
    library, tools,
};
use jian_ui::WgpuWindowHost;
use std::{
    fs,
    time::{Duration, Instant},
};

fn wait(s: &mut Nova) -> Result<()> {
    let start = Instant::now();
    while s.existing.as_ref().unwrap().busy() {
        s.tick()?;
        ensure!(start.elapsed() < Duration::from_secs(20), "Operation timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

const MAIN: &str = "play/game.js";
const SOURCE: &str = "const speed = 2;\nconst lives = 2;\n";
const NEW: &str = "const speed = 3;\nconst lives = 2;\n";
const EDIT: &str = r#"{"edits":[{"file":"play/game.js","before":"speed = 2","after":"speed = 3"}]}"#;

#[test]
fn continue_existing_game() -> Result<()> {
    if std::env::var_os("NOVA_EXISTING_FIXTURE").is_none() {
        let dir = std::env::temp_dir().join(format!("station-existing-{}", library::stamp()));
        fs::create_dir(&dir)?;
        let result = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "existing::tests::continue_existing_game", "--nocapture"])
            .env("NOVA_EXISTING_FIXTURE", &dir)
            .env("HOME", &dir)
            .env("USERPROFILE", &dir)
            .env("OP_NOVA_HOME", dir.join("settings"))
            .env("CODEX_HOME", dir.join(".codex"))
            .output()?;
        fs::remove_dir_all(dir)?;
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        return Ok(());
    }
    let dir = std::path::PathBuf::from(std::env::var_os("NOVA_EXISTING_FIXTURE").unwrap());
    let home = tools::support();
    assert_eq!(home, dir.join("settings"));
    fs::create_dir(&home)?;
    let root = dir.join("灯塔远征");
    fs::create_dir_all(root.join("play"))?;
    fs::create_dir_all(root.join("node_modules"))?;
    fs::write(root.join("node_modules/ignore.js"), "excluded")?;
    fs::write(root.join("play/index.html"), "start")?;
    fs::write(root.join(MAIN), SOURCE)?;
    fs::write(root.join("play/other.js"), "UNSELECTED")?;
    fs::write(root.join("credentials.json"), "private")?;
    fs::write(root.join(".env"), "private")?;
    fs::write(root.join("game.md"), "old draft")?;
    for n in 0..25 {
        fs::write(root.join(format!("play/关卡 {n:02}.js")), "dummy")?;
    }
    workfile::manage::create(&root.join("nova"), "station", Some("灯塔子项目"))?;
    let root = workfile::canonical(&root)?;
    i18n::select(Language::Chinese)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        symlink(root.join(MAIN), root.join("linked.js"))?;
        symlink(&home, root.join("linked"))?;
        fs::create_dir_all(home.join("Harness/node/bin"))?;
        let fake = home.join("Harness/node/bin/codex");
        fs::write(
            &fake,
            format!(
                r#"#!/bin/sh
set -eu
echo "$@" >> "$OP_NOVA_HOME/calls"
if test "$1" = login; then exit 0; fi
test "$1" = exec
test "$(basename "$PWD")" = task
cat > "$OP_NOVA_HOME/sent"
echo '{}'
"#,
                EDIT
            ),
        )?;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755))?;
        assert_eq!(tools::find_bin("codex"), fake);
    }
    let old = dir.join("Legacy");
    fs::create_dir_all(old.join("assets"))?;
    fs::create_dir_all(old.join("src"))?;
    fs::create_dir_all(old.join(".forge"))?;
    fs::write(old.join("game.md"), "draft")?;
    assert!(!scan::external(&old));
    let mut s = Nova::landing()?;
    s.switch_project(editor(&root, false)?)?;
    wait(&mut s)?;
    assert!(s.external_game && s.existing.as_ref().unwrap().external);
    assert!(!root.join(".forge").exists() && !root.join(".forge.lock").exists());
    assert!(!home.join("calls").exists());
    let local = crate::dispatch::generate(
        &s.lib,
        &s.settings,
        4,
        "帮我检查一下目前这个游戏的开发情况,先不要开工",
        None,
    )?;
    assert_eq!(local["local"], true);
    assert!(!local.to_string().contains("UNSELECTED"));
    assert!(local["progress"].get("sources").is_none());
    s.existing_back()?;
    assert_eq!(s.center.as_ref().unwrap().current().unwrap().kind, "existing");
    assert!(s.center_form(crate::center::Op::Upgrade).is_err());
    s.center_open()?;
    wait(&mut s)?;
    let p = s.existing_panel()?;
    assert!(p.report.nested.is_some() && p.report.entries.contains(&MAIN.to_string()));
    assert!(!p.report.sources.iter().any(|v| v.path.starts_with("linked")
        || v.path.starts_with("node_modules")
        || v.path == "credentials.json"
        || v.path == ".env"));
    assert!(!p.report.sources.iter().any(|v| v.path.starts_with("nova/")));
    let base = p.base.clone();
    let index = p.report.sources.iter().position(|f| f.path == MAIN).unwrap();
    s.existing_next()?;
    s.existing_panel()?.select(index)?;
    s.existing_panel()?.prepare("只检查".into())?;
    assert_eq!(s.existing_panel()?.step, Step::Overview);
    assert!(!home.join("calls").exists());
    let selection = BTreeSet::from([MAIN.to_string()]);
    let request = || Request::prepare(&base, &selection, "Increase speed".into());
    for name in [
        "../other.js",
        "nova/scripts/main.js",
        "nova/game.json",
        "linked.js",
        "linked/private.js",
        ".env",
        "./play/game.js",
        "credentials.json",
        "game.md",
        "node_modules/ignore.js",
    ] {
        assert!(
            Request::prepare(&base, &BTreeSet::from([name.to_string()]), "Change speed".into()).is_err(),
            "{name}"
        );
    }
    let req = request()?;
    for bad in [
        EDIT.replace(MAIN, "play/other.js"),
        EDIT.replace("speed = 2", "2"),
        EDIT.replace("speed = 2", "speed = 0"),
        EDIT.replace("speed = 2", ""),
        EDIT.replace("}]", "},{\"file\":\"play/game.js\",\"before\":\"speed\",\"after\":\"pace\"}]"),
    ] {
        assert!(req.review(Copies::create(&home.join(library::stamp()), &req)?, &bad).is_err());
    }
    // A later write failure must roll back the first replacement too.
    let both = home.join("two-files");

    let other = "play/other.js";
    let sel = BTreeSet::from([MAIN.to_string(), other.to_string()]);
    let pair = Request::prepare(&base, &sel, "Change two files".into())?;
    let reply =
        EDIT.replace("}]", r#"},{"file":"play/other.js","before":"UNSELECTED","after":"changed"}]"#);
    let edits = pair.review(Copies::create(&both, &pair)?, &reply)?;
    let perms = root.join(other).metadata()?.permissions();
    let mut deny = perms.clone();
    deny.set_readonly(true);
    fs::set_permissions(root.join(other), deny)?;
    assert!(edits.apply().is_err());
    fs::set_permissions(root.join(other), perms)?;
    assert_eq!(fs::read_to_string(root.join(MAIN))?, SOURCE);
    assert_eq!(fs::read_to_string(root.join(other))?, "UNSELECTED");
    edits.apply()?;
    assert_eq!(fs::read_to_string(root.join(MAIN))?, NEW);
    assert_eq!(fs::read_to_string(root.join(other))?, "changed");
    for (key, data) in &pair.files {
        fs::write(root.join(key), data)?;
    }
    let copy = home.join("copy");
    let proposal = req.review(Copies::create(&copy, &req)?, EDIT)?;
    // An identical backup behind a different directory is not the reviewed backup.
    let backup = copy.join("before/play");
    let saved = copy.join("original");
    fs::rename(&backup, &saved)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("play"), &backup)?;
        assert!(proposal.apply().is_err());
        fs::remove_file(&backup)?;
    }
    fs::create_dir(&backup)?;
    fs::write(backup.join("game.js"), SOURCE)?;
    assert!(proposal.apply().is_err());
    fs::remove_dir_all(&backup)?;
    fs::rename(saved, &backup)?;
    assert_eq!(fs::read_to_string(root.join(MAIN))?, SOURCE);
    fs::write(root.join(MAIN), "other editor")?;
    assert!(proposal.apply().is_err());
    assert_eq!(fs::read_to_string(root.join(MAIN))?, "other editor");
    fs::write(root.join(MAIN), SOURCE)?;
    fs::write(copy.join("after").join(MAIN), "tampered")?;
    assert!(proposal.apply().is_err());
    fs::write(copy.join("after").join(MAIN), NEW)?;
    let moved = root.with_file_name("moved");
    fs::rename(&root, &moved)?;
    fs::create_dir_all(root.join("play"))?;
    fs::write(root.join(MAIN), SOURCE)?;
    assert!(proposal.apply().is_err());
    fs::remove_dir_all(&root)?;
    fs::rename(moved, &root)?;
    assert!(!home.join("calls").exists());
    s.title_inset = 78.;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let v = host.new_entity(|_| s);
    host.mount_root_view(&v);
    let snap = |host: &mut WgpuWindowHost, step: &str| -> Result<()> {
        for (w, h) in [(1100, 704), (390, 844), (844, 390)] {
            host.resize(w, h, 1.)?;
            for (language, tag) in [(Language::Chinese, "zh"), (Language::English, "en")] {
                i18n::select(language)?;
                host.update_entity(&v, |s, cx| {
                    let p = s.existing.as_mut().unwrap();
                    p.summary = p.report.summary();
                    cx.notify();
                });
                let (_, pixels) = host.render_offscreen_rgba8()?;
                for id in ["existing-back", "existing-prev-page", "existing-next-page", "existing-next"] {
                    let r = host
                        .window()
                        .element_bounds(&id.into())
                        .unwrap_or_else(|| panic!("missing {step} {id}"));
                    assert!(
                        r.origin.x >= 0.
                            && r.origin.y >= 0.
                            && r.origin.x + r.size.x <= w as f32
                            && r.origin.y + r.size.y <= h as f32,
                        "{step} {w} {id} {r:?}"
                    );
                }
                if let Ok(dir) = std::env::var("OP_NOVA_QA") {
                    fs::create_dir_all(&dir)?;
                    image::save_buffer(
                        format!("{dir}/existing-{step}-{w}-{tag}.png"),
                        &pixels,
                        w,
                        h,
                        image::ColorType::Rgba8,
                    )?;
                }
            }
        }
        Ok(())
    };
    snap(&mut host, "overview")?;
    let click = |host: &mut WgpuWindowHost, id: &'static str| -> Result<()> {
        let _ = host.render_offscreen_rgba8()?;
        let r = host.window().element_bounds(&id.into()).unwrap();
        assert!(host.click(r.origin + r.size * 0.5));
        Ok(())
    };
    click(&mut host, "existing-next")?;
    snap(&mut host, "files")?;
    click(&mut host, "existing-next-page")?;
    host.update_entity(&v, |s, cx| {
        cx.notify();
        let p = s.existing_panel()?;
        assert_eq!(p.page, 1);
        p.page = 0;
        p.prepare("Increase speed".into())?;
        assert!(s.existing_next().is_err());
        Ok::<_, anyhow::Error>(())
    })?;
    snap(&mut host, "consent")?;
    assert!(!home.join("calls").exists());
    #[cfg(unix)]
    {
        click(&mut host, "existing-next")?;
        host.update_entity(&v, |s, cx| {
            cx.notify();
            wait(s)
        })?;
        assert_eq!(fs::read_to_string(root.join(MAIN))?, SOURCE);
        let calls = fs::read_to_string(home.join("calls"))?;
        assert!(calls.contains("--sandbox read-only") && calls.contains("--disable shell_tool"));
        let sent = fs::read_to_string(home.join("sent"))?;
        assert!(
            sent.contains("Increase speed")
                && sent.contains("speed = 2")
                && !sent.contains("UNSELECTED")
                && !sent.contains("old draft")
        );
        snap(&mut host, "diff")?;
        click(&mut host, "existing-back")?;
        assert_eq!(fs::read_to_string(root.join(MAIN))?, SOURCE);
        host.update_entity(&v, |s, cx| {
            cx.notify();
            s.existing_panel()?.prepare("Increase speed".into())
        })?;
        click(&mut host, "existing-next")?;
        host.update_entity(&v, |s, cx| {
            cx.notify();
            wait(s)
        })?;
        click(&mut host, "existing-next")?;
        snap(&mut host, "confirm")?;
        assert_eq!(fs::read_to_string(root.join(MAIN))?, SOURCE);
        click(&mut host, "existing-next")?;
        host.update_entity(&v, |s, _| {
            let p = s.existing.as_ref().unwrap();
            assert_eq!(p.step, Step::Applied, "{}", s.status);
            let before = p.proposal.as_ref().unwrap().folder().join("before").join(MAIN);
            assert_eq!(fs::read_to_string(before).unwrap(), SOURCE);
        });
    }
    #[cfg(not(unix))]
    proposal.apply()?;
    assert_eq!(fs::read_to_string(root.join(MAIN))?, NEW);
    assert_eq!(fs::read_to_string(root.join("game.md"))?, "old draft");
    assert!(!root.join(".forge").exists() && !root.join(".forge.lock").exists());
    let mut legacy = Nova::landing()?;
    legacy.switch_project(editor(&old, false)?)?;
    assert!(!legacy.external_game);
    legacy.show_center(false)?;
    legacy.center_form(crate::center::Op::Upgrade)?;
    host.update_entity(&v, |s, _| {
        s.inspect_game()?;
        wait(s)?;
        s.existing_open_child()?;
        assert!(s.in_workspace());
        let native = Base::new(&s.lib, &s.opened_directory);
        for name in ["game.json", "web.json", "nova.json", "survival.json"] {
            assert!(
                Request::prepare(&native, &BTreeSet::from([name.to_owned()]), "Change file".into())
                    .is_err()
            );
        }
        let script = "scripts/main.js";
        let key = BTreeSet::from([script.to_owned()]);
        let native_req = Request::prepare(&native, &key, "Change speed".into())?;
        let original = &native_req.files[script];
        let invalid =
            serde_json::json!({"edits":[{"file":script,"before":original,"after":"const = ;"}]});
        let suggestion = native_req
            .review(Copies::create(&home.join("invalid-entry"), &native_req)?, &invalid.to_string())?;
        assert!(suggestion.apply().is_err());
        let valid=serde_json::json!({"edits":[{"file":script,"before":original,"after":format!("// Test only\n{original}")}]});
        let suggestion=native_req.review(Copies::create(&home.join("valid-entry"),&native_req)?,&valid.to_string())?;
        let _lock = s.lib.lock()?;
        assert!(suggestion.apply().is_err());
        let child=BTreeSet::from([format!("nova/{script}")]);
        assert!(Request::prepare(&base,&child,"Change speed".into()).is_err());
        drop(_lock);
        let entry=s.lib.0.join("game.json");
        let saved=fs::read(&entry)?;
        fs::write(&entry,b"{}")?;
        assert!(suggestion.apply().is_err());
        fs::write(&entry,saved)?;
        assert_eq!(fs::read_to_string(s.lib.0.join(script))?, *original);
        suggestion.apply()?;
        assert!(fs::read_to_string(s.lib.0.join(script))?.starts_with("// Test only"));
        workfile::active(&s.lib)?.context("Project no longer readable")?;
        Ok::<_, anyhow::Error>(())
    })?;
    Ok(())
}
