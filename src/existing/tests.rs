use super::change::Copies;
use super::*;
use std::collections::BTreeSet;
fn prepare_all(base: &Base, selected: &BTreeSet<String>, brief: String) -> Result<Request> {
    let mut scope = scope::Scope::default();
    for key in selected {
        scope.toggle(key, true)?;
    }
    Request::prepare(base, &scope, brief)
}

#[test]
fn requests_to_inspect_stay_local() {
    for s in [
        "帮我检查一下目前这个游戏的开发情况,先不要开工",
        "先不要开工",
        "只检查游戏",
        "Check project progress",
        "Review project status (read only)",
        "Fix movement, read-only for now",
        "Fix play/game.js, read-only play/physics.js",
        "修改移动，暂时只读",
        "Fix movement, don't edit.",
        "Fix movement, don't edit for now",
        "Fix play/game.js, do not edit play/physics.js, do not edit any files",
        "先别改代码",
        "修改移动，先不要改。",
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
const SOURCE: &str = "import { rules } from './physics.js';\nconst speed = 2;\nconst lives = 2;\n";
const NEW: &str = "import { rules } from './physics.js';\nconst speed = 3;\nconst lives = 2;\n";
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
    fs::write(root.join("play/physics.js"), "export const rules = { gravity: 3 };")?;
    fs::write(root.join("play/inventory.js"), "import './items.js';\nexport const slots = [];")?;
    fs::write(root.join("play/items.js"), "export const items=[];")?;
    fs::write(root.join("play/inventory.config.js"), "const api_key='FAKE_SECRET';")?;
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
    let mut candidates = p.report.sources.clone();
    let check = |brief: &str| scope::recommend(&base, &p.report.sources, brief, false);
    let explicit = check("修改 play/game.js，参考 play/physics.js，不要发送 play/other.js")?;
    assert_eq!(explicit.paths(true), [MAIN]);
    assert_eq!(explicit.paths(false), ["play/physics.js"]);
    let limited = check("Fix movement in play/game.js, do not change play/physics.js")?;
    assert_eq!(limited.paths(true), [MAIN]);
    assert_eq!(limited.paths(false), ["play/physics.js"]);
    for brief in [
        "Fix play/game.js, read-only play/physics.js",
        "Fix play/game.js, play/physics.js (read only).",
        "修改 play/game.js，play/physics.js 只读参考。",
        "调整 play/game.js；只读参考：play/physics.js！",
        "Fix play/game.js, do not edit play/physics.js",
        "Fix play/game.js, don't edit play/physics.js",
        "Fix play/game.js, don't modify play/physics.js",
        "Fix play/game.js, play/physics.js (don’t change).",
        "修改 play/game.js，play/physics.js 不要改",
        "不要修改 play/physics.js，修改 play/game.js",
        "调整 play/game.js，play/physics.js（不允许修改）",
        "修改 play/game.js，play/physics.js 仅供参考。",
    ] {
        let scope = check(brief)?;
        assert_eq!(scope.paths(true), [MAIN], "{brief}");
        assert_eq!(scope.paths(false), ["play/physics.js"], "{brief}");
        let mut changed = scope.clone();
        assert!(Request::prepare(&base, &scope, brief.to_string()).is_ok());
        changed.toggle("play/physics.js", true)?;
        assert!(Request::prepare(&base, &changed, brief.to_string()).is_err());
    }
    for brief in [
        "Fix movement, read-only for now",
        "Fix play/game.js, read-only missing.js",
        "只读参考 play/physics.js",
        "改动的事以后再说，先只读检查",
    ] {
        assert!(check(brief).is_err(), "{brief}");
    }
    let exclude = check("调整 play/game.js，不要读取 play/physics.js")?;
    assert!(!exclude.choices.contains_key("play/physics.js"));
    let mut override_exclusion = exclude;
    override_exclusion.toggle("play/physics.js", false)?;
    assert!(
        Request::prepare(&base, &override_exclusion, "调整 play/game.js，不要读取 play/physics.js".into())
            .is_err()
    );
    assert!(check("只检查开发进度").is_err());
    candidates.reverse();
    let same = scope::recommend(&base, &candidates, "提高飞船的移动速度", false)?;
    assert_eq!(same.paths(true), [MAIN]);
    assert_eq!(same.paths(false), ["play/physics.js"]);
    let index = p.report.sources.iter().position(|f| f.path == MAIN).unwrap();
    s.existing_next()?;
    s.type_str("只检查");
    s.existing_next()?;
    assert_eq!(s.existing_panel()?.step, Step::Overview);
    assert!(!home.join("calls").exists());
    s.existing_next()?;
    s.select_all = true;
    s.type_str("新增背包排序按钮");
    s.existing_next()?;
    wait(&mut s)?;
    let p = s.existing_panel()?;
    assert_eq!(p.step, Step::Consent);
    assert_eq!(p.scope.paths(true), ["play/inventory.js"]);
    assert_eq!(p.scope.paths(false), ["play/items.js"]);
    let snapshot = p.request.as_ref().unwrap().clone();
    let invalid = r#"{"edits":[{"file":"play/inventory.js","before":"slots","after":"allSlots"},{"file":"play/items.js","before":"items","after":"loot"}]}"#;
    let staged = Copies::create(&home.join("readonly"), &snapshot)?;
    assert!(snapshot.review(staged, invalid).is_err());
    assert!(!home.join("readonly/after/play/inventory.js").exists());
    fs::write(root.join("play/items.js"), "new reference")?;
    assert!(snapshot.propose().is_err());
    fs::write(root.join("play/items.js"), "export const items=[];")?;
    s.adjust_scope()?;
    let p = s.existing_panel()?;
    assert!(p.request.is_none());
    p.select(index, true)?;
    assert!(p.scope.editable(MAIN));
    p.select(index, false)?;
    assert!(!p.scope.editable(MAIN));
    p.select(index, false)?;
    assert!(!p.scope.choices.contains_key(MAIN));
    s.existing_back()?;
    s.select_all = true;
    s.type_str("xyzzy frobnicate");
    s.existing_next()?;
    assert!(wait(&mut s).is_err());
    let p = s.existing_panel()?;
    assert!(p.scope.choices.is_empty() && p.step == Step::Files);
    assert!(p.prepare().is_err());
    s.existing_back()?;
    s.select_all = true;
    s.type_str("Increase speed");
    s.adjust_scope()?;
    s.existing_panel()?.select(index, true)?;
    s.existing_panel()?.prepare()?;
    s.existing_back()?;
    s.existing_back()?;
    assert!(!home.join("calls").exists());
    let selection = BTreeSet::from([MAIN.to_string()]);
    let request = || prepare_all(&base, &selection, "Increase speed".into());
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
            prepare_all(&base, &BTreeSet::from([name.to_string()]), "Change speed".into()).is_err(),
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
    let pair = prepare_all(&base, &sel, "Change two files".into())?;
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
                let ids: &[&str] = match step {
                    "rules" | "no-rules" => &["rules-back", "rules-prev", "rules-next", "rules-add"],
                    "edit-rule" | "blank-rule" => &["rules-back", "rules-save"],
                    "no-match" => &["rules-back"],
                    "review-rule" | "model-rules" => {
                        &["rules-back", "rule-page-prev", "rule-page-next", "review-next"]
                    }
                    "preferences" | "prefs-tools" => &["prefs-back", "prefs-notes"],
                    "releases" => &["prefs-back"],
                    _ => &["existing-back", "existing-prev-page", "existing-next-page", "existing-next"],
                };
                for &id in ids {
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
    snap(&mut host, "brief")?;
    let original_brief = host.read_entity(&v, |s| s.existing.as_ref().unwrap().brief.clone());
    let indexed = |host: &mut WgpuWindowHost, tag: &'static str, i: usize| -> Result<()> {
        let _ = host.render_offscreen_rgba8()?;
        let r = host.window().element_bounds(&(tag, i).into()).unwrap();
        assert!(host.click(r.origin + r.size * 0.5));
        Ok(())
    };
    click(&mut host, "studio-settings")?;
    snap(&mut host, "preferences")?;
    indexed(&mut host, "prefs-language", 1)?;
    assert_eq!(i18n::current(), Language::Chinese);
    indexed(&mut host, "prefs-language", 2)?;
    assert_eq!(i18n::current(), Language::English);
    indexed(&mut host, "prefs-tab", 1)?;
    snap(&mut host, "prefs-tools")?;
    indexed(&mut host, "prefs-local", 1)?;
    assert!(host.read_entity(&v, |s| !s.alert && !s.status.is_empty()));
    assert!(!root.join("tools.json").exists());
    click(&mut host, "prefs-notes")?;
    snap(&mut host, "releases")?;
    host.update_entity(&v, |s, cx| {
        s.type_str("never type behind settings");
        crate::desktop::key(s, &Key::Named(NamedKey::Escape), None, ModifiersState::empty())?;
        assert!(s.preferences.is_none() && s.typing);
        assert_eq!(s.existing_panel()?.brief, original_brief);
        cx.notify();
        Ok::<_, anyhow::Error>(())
    })?;
    click(&mut host, "studio-rules")?;
    snap(&mut host, "no-rules")?;
    click(&mut host, "rules-add")?;
    let long = |title: &str, chunk: &str, end: &str| {
        let head = format!("{title}\n\n");
        let len = 10_000 - head.chars().count() - end.chars().count();
        let body: String = chunk.chars().cycle().take(len).collect();
        format!("{head}{body}{end}")
    };
    let title = "3D 建模总体要求";
    let a =
        long(title, "保留角色的比例，建模完成后检查动作和材质。\n支持预览和导出 GLB。\n\n", "FIRST_END");
    let b = long("界面设计", "长列表请分页，操作按钮始终可见。适配中文、英文和横竖屏。🪐\n", "SECOND_END");
    let (first, second) = (a.as_str(), b.as_str());
    host.update_entity(&v, |s, cx| {
        s.type_str(title);
        crate::desktop::key(s, &Key::Named(NamedKey::Enter), None, ModifiersState::empty())?;
        s.type_str(&first[title.len() + 1..].replace('\n', "\r\n"));
        assert!(s.rules_input("x", false).is_err());
        assert_eq!(s.rules_panel()?.draft, first);
        crate::desktop::key(s, &Key::Named(NamedKey::Home), None, ModifiersState::empty())?;
        cx.notify();
        Ok::<_, anyhow::Error>(())
    })?;
    snap(&mut host, "edit-rule")?;
    click(&mut host, "rule-page-next")?;
    assert!(host.read_entity(&v, |s| s.guidelines.as_ref().unwrap().caret > 0));
    click(&mut host, "rule-page-prev")?;
    click(&mut host, "rules-save")?;
    snap(&mut host, "blank-rule")?;
    let both = || crate::guidelines::Guidance::for_task(crate::guidelines::Task::Brief, "3D 建模和界面");
    let texts = |g: &crate::guidelines::Guidance| g.selected().map(|r| r.text.clone()).collect::<Vec<_>>();
    host.update_entity(&v, |s, cx| {
        use crate::guidelines::Mode;
        cx.notify();
        let p = s.rules_panel()?;
        assert!(p.mode == Mode::Add && p.saved && p.draft.is_empty() && p.caret == 0);
        let prev = both()?;
        assert_eq!(texts(&prev), [first]);
        s.type_str(second);
        crate::desktop::key(s, &Key::Named(NamedKey::Enter), None, ModifiersState::CONTROL)?;
        assert_eq!(texts(&both()?), [first, second]);
        assert!(prev.verify().is_err());
        assert!(s.rules_panel()?.draft.is_empty());
        s.type_str("保留键盘操作，支持自定义快捷键。");
        s.rules_save()?;
        s.rules_back()?;
        s.rules_toggle(2)?;
        s.rules_start(Mode::Edit(2))?;
        s.select_all = true;
        s.type_str("DRAFT_GUIDE");
        s.rules_save()?;
        assert_eq!(texts(&both()?), [first, second]);
        s.rules_start(Mode::Delete(2))?;
        s.rules_back()?;
        s.rules_back()?;
        s.open_rules()?;
        let saved = &s.rules_panel()?.rules;
        assert_eq!(saved.len(), 3);
        assert!(!saved[2].enabled && saved[2].text == "DRAFT_GUIDE");
        Ok::<_, anyhow::Error>(())
    })?;
    click(&mut host, "rules-back")?;
    host.update_entity(&v, |s, cx| {
        cx.notify();
        s.preview_rules(2)?;
        let page = s.rules_panel()?;
        assert_eq!(page.rules.len(), 1);
        assert_eq!(page.draft, first);
        Ok::<_, anyhow::Error>(())
    })?;
    snap(&mut host, "model-rules")?;
    click(&mut host, "rules-back")?;
    host.update_entity(&v, |s, cx| {
        cx.notify();
        s.preview_rules(3)?;
        assert!(s.rules_panel()?.rules.is_empty());
        Ok::<_, anyhow::Error>(())
    })?;
    snap(&mut host, "no-match")?;
    click(&mut host, "rules-back")?;
    click(&mut host, "studio-rules")?;
    indexed(&mut host, "rule-pin", 1)?;
    snap(&mut host, "rules")?;
    host.update_entity(&v, |s, cx| {
        use crate::guidelines::Mode;
        assert!(s.rules_panel()?.rules[1].always);
        s.rules_start(Mode::Delete(2))?;
        s.rules_save()?;
        s.rules_start(Mode::Add)?;
        s.type_str("音效设计 · AUDIO_ONLY");
        s.rules_save()?;
        s.rules_back()?;
        s.rules_back()?;
        assert_eq!(s.existing_panel()?.brief, original_brief);
        cx.notify();
        Ok::<_, anyhow::Error>(())
    })?;
    assert_eq!(texts(&both()?), [first, second]);
    assert!(!root.join("design-requirements.json").exists());
    assert!(!home.join("calls").exists());
    host.update_entity(&v, |s, cx| {
        cx.notify();
        s.select_all = true;
        s.type_str("提高飞船的移动速度，调整飞船的 3D 建模");
        crate::desktop::key(s, &Key::Named(NamedKey::Enter), None, ModifiersState::CONTROL)?;
        wait(s)?;
        assert_eq!(s.existing_panel()?.step, Step::Consent);
        assert!(s.existing_next().is_err());
        Ok::<_, anyhow::Error>(())
    })?;
    snap(&mut host, "consent")?;
    click(&mut host, "existing-review-rules")?;
    snap(&mut host, "review-rule")?;
    click(&mut host, "rule-page-next")?;
    click(&mut host, "review-next")?;
    host.update_entity(&v, |s, cx| {
        cx.notify();
        s.type_str("should not edit");
        assert_eq!(s.rules_panel()?.draft, second);
        Ok::<_, anyhow::Error>(())
    })?;
    click(&mut host, "rules-back")?;
    assert!(host.read_entity(&v, |s| s.existing.as_ref().unwrap().step == Step::Consent));
    assert!(!home.join("calls").exists());
    let snapshot = host.read_entity(&v, |s| s.existing.as_ref().unwrap().request.clone().unwrap());
    assert_eq!(snapshot.guidance.total(), 3);
    assert_eq!(texts(&snapshot.guidance), [first, second]);
    let path = home.join("design-requirements.json");
    let saved = fs::read(&path)?;
    fs::write(&path, "[]")?;
    assert!(snapshot.propose().is_err());
    assert!(!home.join("calls").exists());
    fs::write(&path, saved)?;
    click(&mut host, "existing-adjust")?;
    snap(&mut host, "files")?;
    click(&mut host, "existing-next-page")?;
    host.update_entity(&v, |s, cx| {
        cx.notify();
        let p = s.existing_panel()?;
        assert_eq!(p.page, 1);
        assert_eq!(p.scope.paths(true), [MAIN]);
        assert_eq!(p.scope.paths(false), ["play/physics.js"]);
        p.page = 0;
        Ok::<_, anyhow::Error>(())
    })?;
    click(&mut host, "existing-next")?;
    host.resize(1100, 704, 1.)?;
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
        let sent_rules = serde_json::to_string(&[first, second])?;
        assert!(sent.find(&sent_rules).unwrap() < sent.find("提高飞船的移动速度").unwrap());
        assert!(
            !sent.contains("保留键盘操作，支持自定义快捷键。")
                && !sent.contains("DRAFT_GUIDE")
                && !sent.contains("AUDIO_ONLY")
        );
        assert!(
            sent.contains("提高飞船的移动速度")
                && sent.contains("speed = 2")
                && !sent.contains("UNSELECTED")
                && !sent.contains("old draft")
        );
        let input: serde_json::Value = serde_json::from_str(sent.lines().last().unwrap())?;
        assert_eq!(input["editable"], serde_json::json!([MAIN]));
        assert_eq!(input["readOnly"], serde_json::json!(["play/physics.js"]));
        assert_eq!(input["files"].as_object().unwrap().len(), 2);
        assert!(sent.contains("gravity") && !sent.contains("FAKE_SECRET"));
        snap(&mut host, "diff")?;
        click(&mut host, "existing-back")?;
        assert_eq!(fs::read_to_string(root.join(MAIN))?, SOURCE);
        host.update_entity(&v, |s, cx| {
            cx.notify();
            s.existing_panel()?.prepare()
        })?;
        host.resize(1100, 704, 1.)?;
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
                prepare_all(&native, &BTreeSet::from([name.to_owned()]), "Change file".into())
                    .is_err()
            );
        }
        let script = "scripts/main.js";
        let key = BTreeSet::from([script.to_owned()]);
        let native_req = prepare_all(&native, &key, "Change speed".into())?;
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
        assert!(prepare_all(&base,&child,"Change speed".into()).is_err());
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
