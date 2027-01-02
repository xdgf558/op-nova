//! Native workspace interaction checks.

use super::*;
use crate::{
    i18n::{self, Language},
    library,
    workfile::manage,
};
use jian_ui::{ElementId, WgpuWindowHost};
use std::{
    fs,
    time::{Duration, Instant},
};

#[test]
fn workspace_interactions() -> Result<()> {
    if std::env::var_os("NOVA_WORKSPACE_FIXTURE").is_none() {
        let dir = std::env::temp_dir().join(format!("nova-workspace-{}", library::stamp()));
        fs::create_dir(&dir)?;
        let res = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "workspace::tests::workspace_interactions", "--nocapture"])
            .env("NOVA_WORKSPACE_FIXTURE", &dir)
            .env("OP_NOVA_HOME", &dir)
            .env("HOME", &dir)
            .env("USERPROFILE", &dir)
            .output()?;
        fs::remove_dir_all(dir)?;
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        return Ok(());
    }
    let dir = crate::tools::support();
    assert_eq!(Some(dir.as_os_str()), std::env::var_os("NOVA_WORKSPACE_FIXTURE").as_deref());
    // Windows may give us an 8.3 spelling for TEMP. Exercise a
    // noncanonical project path on every host, even with a plain TEMP.
    fs::create_dir(dir.join("navigation"))?;
    let root = dir.join("navigation/../Bunker Four");
    i18n::select(Language::Chinese)?;
    manage::create(&root, "station", Some("信号回收 · 四号地堡"))?;
    let lib = Library::open(&root, false)?;
    let original = fs::read(root.join("game.md"))?;
    fs::create_dir(root.join("textures"))?;
    for i in 0..27 {
        fs::write(root.join(format!("content/补给品 {i:02}.json")), "{}")?;
    }
    fs::write(root.join("textures/wing.png"), crate::battle::sprite(false))?;
    // Opening a specific good image must not decode a different, broken first image.
    fs::write(root.join("00.op"), library::doc(&crate::samples::probe(), "good")?)?;
    fs::write(root.join("01.png"), b"corrupt")?;
    // An older installation may have an automatic install pending in this
    // settings directory. Even a startup with updates enabled must leave it alone.
    assert!(crate::update::manual_only());
    let previous = ["auto-install", "update-error.txt"];
    for name in previous {
        fs::write(dir.join(name), b"old")?;
    }
    let mut s = Nova::landing()?;
    s.updater.init(true);
    for index in 0..4 {
        assert!(s.updater.action(index).is_err());
    }
    assert!(!s.updater.enabled && !s.updater.automatic && !s.updater.busy());
    s.title_inset = 78.;
    s.switch_project(lib)?;
    assert!(s.in_workspace());
    assert_eq!(s.current, "00.op");
    #[cfg(unix)]
    {
        let bad = dir.join("bad:name.png");
        fs::copy(root.join("textures/wing.png"), &bad)?;
        assert!(s.import(&bad).is_err());
        assert!(!root.join("bad:name.png").exists());
    }
    // CLI and generated assets take the same final write path as drag and drop.
    let plain = Library::open(&root, false)?;
    assert!(plain.import(&root.join("textures/wing.png"), Some("bad:name")).is_err());
    assert!(plain.add("bad:name", "png", crate::battle::sprite(false)).is_err());
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let view = host.new_entity(|_| s);
    host.mount_root_view(&view);
    let ready = |host: &mut WgpuWindowHost| -> Result<()> {
        let start = Instant::now();
        loop {
            if host.update_entity(&view, |s, cx| {
                cx.notify();
                s.tick()?;
                Ok::<_, anyhow::Error>(
                    s.center.is_none()
                        && s.busy.is_none()
                        && s.workspace.as_ref().is_some_and(|ws| {
                            !ws.scanning()
                                && ws.index.is_some()
                                && ws.preview_job.is_none()
                                && ws.versions.as_ref().is_none_or(|p| !p.busy())
                                && ws.inbox.as_ref().is_none_or(|p| !p.busy())
                                && ws.builds.as_ref().is_none_or(|p| !p.busy())
                        }),
                )
            })? {
                break;
            }
            ensure!(start.elapsed() < Duration::from_secs(25), "Index timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    };
    let click = |host: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
        let _ = host.render_offscreen_rgba8()?;
        let r = host.window().element_bounds(&id).unwrap_or_else(|| panic!("No control {id:?}"));
        assert!(host.click(r.origin + r.size * 0.5), "Failed click {id:?}");
        Ok(())
    };
    let snap = |host: &mut WgpuWindowHost, name: &str, w: u32, h: u32| -> Result<()> {
        let (_, pixels) = host.render_offscreen_rgba8()?;
        if let Ok(dir) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&dir)?;
            image::save_buffer(format!("{dir}/{name}.png"), &pixels, w, h, image::ColorType::Rgba8)?;
        }
        Ok(())
    };
    ready(&mut host)?;
    for (w, h) in [(1320, 816), (1100, 704), (704, 1100), (390, 844)] {
        host.resize(w, h, 1.)?;
        for (lang, id) in [(Language::Chinese, "zh"), (Language::English, "en")] {
            i18n::select(lang)?;
            host.update_entity(&view, |s, cx| {
                s.workspace().unwrap().filter_by(None);
                cx.notify();
            });
            snap(&mut host, &format!("workspace-{id}-{w}"), w, h)?;
            let size = host.read_entity(&view, |s| s.workspace.as_ref().unwrap().page_size);
            let mut bottom = 0.;
            for i in 0..size {
                let r = host.window().element_bounds(&("ws-resource", i).into()).unwrap();
                assert!(r.origin.y >= bottom && r.size.y > 38.);
                bottom = r.origin.y + r.size.y;
            }
            let forward = host.window().element_bounds(&("ws-files", 1).into()).unwrap();
            assert!(forward.origin.y >= bottom && forward.origin.y + forward.size.y < h as f32);
            click(&mut host, ("ws-files", 1).into())?;
            assert_eq!(host.read_entity(&view, |s| s.workspace.as_ref().unwrap().selected), size);
            click(&mut host, ("ws-files", 0).into())?;
            click(&mut host, "ws-search".into())?;
            host.update_entity(&view, |s, cx| -> Result<()> {
                s.type_str("camp.json地");
                crate::desktop::key(s, &Key::Named(NamedKey::Backspace), None, ModifiersState::empty())?;
                assert_eq!(s.workspace()?.visible.len(), 1);
                assert_eq!(s.workspace()?.current().unwrap().path, "content/camp.json");
                cx.notify();
                Ok(())
            })?;
            click(&mut host, ("ws-resource", 0).into())?;
            snap(&mut host, &format!("details-{id}-{w}"), w, h)?;
            for id in [
                "ws-reveal",
                "ws-open",
                "ws-copy-path",
                "project",
                "studio-settings",
                "run-game",
                "package",
            ] {
                let r = host.window().element_bounds(&id.into()).unwrap();
                assert!(
                    r.origin.x >= 0.
                        && r.origin.y >= 0.
                        && r.origin.x + r.size.x <= w as f32
                        && r.origin.y + r.size.y <= h as f32,
                    "{id} {r:?}"
                );
            }
            click(&mut host, "project".into())?;
            click(&mut host, ("option", 6).into())?;
            snap(&mut host, &format!("about-{id}-{w}"), w, h)?;
            assert!(host.window().element_bounds(&("option", 1).into()).is_none());
            let close = host.window().element_bounds(&"prefs-back".into()).unwrap();
            assert!(close.origin.x >= 20. && close.origin.x + close.size.x <= w as f32 - 20.);
            assert!(host.read_entity(&view, |s| !s.updater.busy()
                && s.preferences == Some(crate::studio::Preferences::Releases)));
            let mut bottom = 0.;
            for index in 0..3 {
                let r = host.window().element_bounds(&("release-note", index).into()).unwrap();
                assert!(
                    r.origin.y >= bottom
                        && r.size.y > 40.
                        && r.origin.x >= 0.
                        && r.origin.x + r.size.x <= w as f32
                );
                bottom = r.origin.y + r.size.y;
            }
            assert!(
                bottom <= close.origin.y
                    && host.window().element_bounds(&("release-note", 3).into()).is_none()
            );
            click(&mut host, "prefs-back".into())?;
            assert!(
                host.read_entity(&view, |s| s.preferences.is_none()
                    && s.menu.is_none()
                    && !s.updater.restart)
            );
            click(&mut host, "studio-settings".into())?;
            click(&mut host, ("prefs-tab", 1).into())?;
            snap(&mut host, &format!("prefs-tools-{id}-{w}"), w, h)?;
            click(&mut host, "prefs-back".into())?;
            click(&mut host, ("ws-reference", 0).into())?;
            assert_eq!(
                host.read_entity(&view, |s| s.workspace.as_ref().unwrap().current().unwrap().path.clone()),
                "content/bunker.json"
            );
            if w < 968 {
                click(&mut host, ("ws-tab", 0).into())?;
                snap(&mut host, &format!("tools-{id}-{w}"), w, h)?;
            }
            click(&mut host, ("ws-filter", 6).into())?;
            snap(&mut host, &format!("flow-{id}-{w}"), w, h)?;
            let music = host.window().element_bounds(&"flow-music".into()).unwrap();
            let effect = host.window().element_bounds(&"flow-effect".into()).unwrap();
            assert!(music.origin.x >= 0. && music.origin.x + music.size.x <= effect.origin.x);
            assert!(effect.origin.x + effect.size.x <= w as f32 && effect.size.y >= 30.);
            assert_eq!(effect.origin.y, music.origin.y);
            if w < 968 {
                click(&mut host, ("ws-tab", 0).into())?;
            }
            click(&mut host, ("ws-tool", Module::Script as usize).into())?;
            assert_eq!(
                host.read_entity(&view, |s| s.workspace.as_ref().unwrap().current().unwrap().path.clone()),
                "scripts/main.js"
            );
        }
    }
    for name in previous {
        assert_eq!(fs::read(dir.join(name))?, b"old");
    }
    assert!(!dir.join("updates-off").exists());
    assert_eq!(fs::read(root.join("game.md"))?, original);
    host.resize(1100, 704, 1.)?;
    {
        // Match the UI, including the canonical path and identity it pinned.
        let project = host.read_entity(&view, |s| s.lib.clone());
        assert_eq!(project.0, workfile::canonical(&root)?);
        assert!(project.project_id().is_some());
        for i in 1..=10 {
            workfile::history::snapshot(&project, &format!("地堡测试  {i}"))?;
        }
        click(&mut host, "ws-history".into())?;
        ready(&mut host)?;
        click(&mut host, "history-name".into())?;
        host.update_entity(&view, |s, cx| {
            s.type_str("敌人平衡调整前");
            cx.notify();
        });
        click(&mut host, "history-save".into())?;
        ready(&mut host)?;
        assert_eq!(workfile::history::list(&project)?.snapshots[0].note, "敌人平衡调整前");
        let edited = root.join("content/bunker.json");
        let saved = fs::read(&edited)?;
        let changed = String::from_utf8(saved.clone())?.replacen("70", "100", 1);
        assert_ne!(changed.as_bytes(), saved);
        fs::write(&edited, &changed)?;
        for i in 0..16 {
            fs::write(root.join(format!("content/补给品 {i:02}.json")), r#"{"test":1}"#)?;
        }
        click(&mut host, "history-refresh".into())?;
        ready(&mut host)?;
        assert_eq!(host.read_entity(&view, |s| s.versions().unwrap().count()), 17);
        for (w, h) in [(1100, 704), (704, 1100), (390, 844), (1320, 816)] {
            host.resize(w, h, 1.)?;
            for (lang, code) in [(Language::Chinese, "zh"), (Language::English, "en")] {
                i18n::select(lang)?;
                if w < 826 {
                    click(&mut host, "history-show-list".into())?;
                }
                snap(&mut host, &format!("history-{code}-{w}"), w, h)?;
                if w < 826 {
                    click(&mut host, "history-show-diff".into())?;
                }
                snap(&mut host, &format!("changes-{code}-{w}"), w, h)?;
                let rows = host.read_entity(&view, |s| s.versions().unwrap().diff_size);
                let last = host.window().element_bounds(&("history-edit", rows - 1).into()).unwrap();
                let next = host.window().element_bounds(&("history-changes", 1).into()).unwrap();
                assert!(last.origin.y + last.size.y <= next.origin.y);
                click(&mut host, ("history-changes", 1).into())?;
                assert_eq!(host.read_entity(&view, |s| s.versions().unwrap().change), rows);
                click(&mut host, ("history-changes", 0).into())?;
                click(&mut host, "history-restore".into())?;
                snap(&mut host, &format!("restore-{code}-{w}"), w, h)?;
                for id in ["history-confirm", "history-cancel"] {
                    let r = host.window().element_bounds(&id.into()).unwrap();
                    assert!(
                        r.origin.x >= 0.
                            && r.origin.x + r.size.x <= w as f32
                            && r.origin.y + r.size.y <= h as f32
                    );
                }
                click(&mut host, "history-cancel".into())?;
                assert_eq!(fs::read_to_string(&edited)?, changed);
            }
        }
        host.resize(1100, 704, 1.)?;
        click(&mut host, ("history-pages", 1).into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.versions().unwrap().selected) > 0);
        click(&mut host, ("history-pages", 0).into())?;
        ready(&mut host)?;
        click(&mut host, "history-restore".into())?;
        fs::write(&edited, "externally changed")?;
        click(&mut host, "history-confirm".into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.versions().unwrap().error.is_some()));
        assert_eq!(fs::read_to_string(&edited)?, "externally changed");
        click(&mut host, "history-refresh".into())?;
        ready(&mut host)?;
        click(&mut host, "history-restore".into())?;
        click(&mut host, "history-confirm".into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.versions().is_none() && s.in_workspace()));
        assert_eq!(fs::read(&edited)?, saved);
        assert_eq!(
            workfile::history::list(&project)?.snapshots[0].cause,
            workfile::history::Cause::BeforeRestore
        );
        host.update_entity(&view, |s, cx| {
            cx.notify();
            s.show_center(false)
        })?;
        let target = workfile::history::list(&project)?.snapshots[0].id.clone();
        workfile::history::interrupt_restore(&project, &target)?;
        assert_ne!(fs::read(&edited)?, saved);
        for (lang, code, w, h) in
            [(Language::English, "en", 390, 844), (Language::Chinese, "zh", 1100, 704)]
        {
            host.resize(w, h, 1.)?;
            i18n::select(lang)?;
            click(&mut host, "center-open".into())?;
            snap(&mut host, &format!("recovery-{code}-{w}"), w, h)?;
            click(&mut host, "recover-cancel".into())?;
            assert_ne!(fs::read(&edited)?, saved);
        }
        click(&mut host, "center-open".into())?;
        click(&mut host, "recover-confirm".into())?;
        ready(&mut host)?;
        assert_eq!(fs::read(&edited)?, saved);
        assert!(host.read_entity(&view, |s| s.in_workspace()));
        // Losing one object in the newest snapshot must not strand a
        // healthy older version behind a failed initial comparison.
        let brief = root.join("game.md");
        let private = b"object that will be lost";
        fs::write(&brief, private)?;
        workfile::history::snapshot(&project, "broken")?;
        fs::write(&brief, &original)?;
        fs::remove_file(root.join(".forge/history/objects").join(workfile::digest(private)))?;
        click(&mut host, "ws-history".into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| {
            let p = s.versions().unwrap();
            p.comparison.is_none() && p.error.is_some() && p.list.snapshots.len() >= 2
        }));
        click(&mut host, ("history-item", 1).into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.versions().unwrap().comparison.is_some()));
        click(&mut host, "history-back".into())?;
        ready(&mut host)?;
    }
    {
        use workfile::proposals;
        let project = host.read_entity(&view, |s| s.lib.clone());
        let pack = "content/bunker.json";
        let path = root.join(pack);
        let before = fs::read_to_string(&path)?;
        host.update_entity(&view, |s, cx| {
            cx.notify();
            s.workspace()?.jump(pack)
        })?;
        let edits = serde_json::json!([
            {"file":pack,"pointer":"/enemies/0/hp","before":70,"after":100},
            {"file":pack,"pointer":"/enemies/0/damage","before":9,"after":11},
            {"file":pack,"pointer":"/enemies/0/speed","before":57,"after":59},
            {"file":pack,"pointer":"/enemies/0/range","before":40,"after":44},
            {"file":pack,"pointer":"/weapons/0/capacity","before":12,"after":14},
            {"file":pack,"pointer":"/weapons/0/damage","before":42,"after":51},
            {"file":pack,"pointer":"/rewards/1/items/0/qty","before":4,"after":6},
            {"file":pack,"pointer":"/rewards/0/items/0/qty","before":12,"after":15}
        ]);
        for i in 1..=11 {
            proposals::propose_balance(&project, &format!("潜伏者与守卫掉落 · {i}"), &edits)?;
        }
        click(&mut host, "ws-proposals".into())?;
        ready(&mut host)?;
        assert_eq!(host.read_entity(&view, |s| s.inbox().unwrap().count()), 8);
        for (w, h) in [(1320, 816), (1100, 704), (704, 1100), (390, 844)] {
            host.resize(w, h, 1.)?;
            for (lang, code) in [(Language::Chinese, "zh"), (Language::English, "en")] {
                i18n::select(lang)?;
                if w < 850 {
                    click(&mut host, "inbox-list".into())?;
                }
                snap(&mut host, &format!("inbox-{code}-{w}"), w, h)?;
                click(&mut host, "inbox-compose".into())?;
                host.update_entity(&view, |s, cx| {
                    cx.notify();
                    s.inbox_mut().unwrap().route.candidates = (1..=16)
                        .map(|i| {
                            crate::routing::Target::new(
                                &format!("Test provider {i}"),
                                &format!("test-model-{i}"),
                            )
                        })
                        .collect();
                    s.select_all = true;
                    s.type_str(tr(
                        "潜伏者生命提高到 100，掉落 6 个零件",
                        "Raise crawler HP to 100 and drop 6 scrap",
                    ));
                });
                snap(&mut host, &format!("balance-{code}-{w}"), w, h)?;
                click(&mut host, "inbox-inspect".into())?;
                snap(&mut host, &format!("recipients-{code}-{w}"), w, h)?;
                assert!(host.window().element_bounds(&"inbox-send".into()).is_none());
                assert!(
                    host.update_entity(&view, |s, _| s.proposal_request(inbox::Request::Generate)).is_err()
                );
                let pages =
                    host.read_entity(&view, |s| s.inbox().unwrap().reader.as_ref().unwrap().count());
                for _ in 1..pages {
                    click(&mut host, "reader-next".into())?;
                }
                snap(&mut host, &format!("recipients-last-{code}-{w}"), w, h)?;
                let send = host.window().element_bounds(&"inbox-send".into()).unwrap();
                assert!(send.origin.y + send.size.y <= h as f32);
                click(&mut host, "reader-close".into())?;
                click(&mut host, "inbox-compose-cancel".into())?;
                click(&mut host, ("inbox-field", 0).into())?;
                snap(&mut host, &format!("field-{code}-{w}"), w, h)?;
                click(&mut host, "reader-close".into())?;
                snap(&mut host, &format!("proposal-{code}-{w}"), w, h)?;
                let size = host.read_entity(&view, |s| s.inbox().unwrap().page_size);
                let last = host.window().element_bounds(&("inbox-field", size - 1).into()).unwrap();
                let next = host.window().element_bounds(&("inbox-fields", 1).into()).unwrap();
                assert!(last.origin.y + last.size.y <= next.origin.y);
                click(&mut host, "inbox-accept".into())?;
                snap(&mut host, &format!("adopt-{code}-{w}"), w, h)?;
                for id in ["inbox-confirm", "inbox-cancel", "inbox-copy"] {
                    let r = host.window().element_bounds(&id.into()).unwrap();
                    assert!(
                        r.origin.x >= 0.
                            && r.origin.y >= 0.
                            && r.origin.x + r.size.x <= w as f32
                            && r.origin.y + r.size.y <= h as f32
                    );
                }
                click(&mut host, "inbox-cancel".into())?;
                assert_eq!(fs::read_to_string(&path)?, before);
            }
        }
        host.resize(1100, 704, 1.)?;
        click(&mut host, ("inbox-fields", 1).into())?;
        assert!(host.read_entity(&view, |s| s.inbox().unwrap().field) > 0);
        click(&mut host, ("inbox-pages", 1).into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.inbox().unwrap().selected) > 0);
        click(&mut host, "inbox-reject".into())?;
        click(&mut host, "inbox-confirm".into())?;
        ready(&mut host)?;
        assert_eq!(proposals::list(&project)?.items.len(), 10);
        assert_eq!(fs::read_to_string(&path)?, before);
        click(&mut host, "inbox-accept".into())?;
        fs::write(&path, format!("{before} "))?;
        click(&mut host, "inbox-confirm".into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.inbox().unwrap().error.is_some()));
        assert_eq!(fs::read_to_string(&path)?, format!("{before} "));
        fs::write(&path, &before)?;
        click(&mut host, "inbox-refresh".into())?;
        ready(&mut host)?;
        click(&mut host, "inbox-accept".into())?;
        click(&mut host, "inbox-confirm".into())?;
        ready(&mut host)?;
        assert!(host.read_entity(&view, |s| s.in_workspace() && s.inbox().is_none()));
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(doc["enemies"][0]["hp"], 100);
        let safety = &workfile::history::list(&project)?.snapshots[0];
        assert_eq!(safety.cause, workfile::history::Cause::BeforeProposal);
        click(&mut host, "ws-history".into())?;
        ready(&mut host)?;
        click(&mut host, "history-restore".into())?;
        click(&mut host, "history-confirm".into())?;
        ready(&mut host)?;
        assert_eq!(fs::read_to_string(&path)?, before);
    }
    click(&mut host, "package".into())?;
    ready(&mut host)?;
    for (lang, code) in [(Language::Chinese, "zh"), (Language::English, "en")] {
        i18n::select(lang)?;
        click(&mut host, "build-refresh".into())?;
        ready(&mut host)?;
        host.read_entity(&view, |s| {
            let p = s.builds().unwrap();
            assert!(p.problem.is_none(), "{:?}", p.problem);
            assert_eq!(p.target().unwrap().target, "web");
            assert!(p.target().unwrap().ready);
            assert!(p.report.as_ref().unwrap().targets.iter().any(|t| !t.ready));
        });
        for (w, h) in [(1320, 816), (1100, 704), (704, 1100), (390, 844)] {
            host.resize(w, h, 1.)?;
            click(&mut host, ("build-tab", 0).into())?;
            snap(&mut host, &format!("builds-{code}-{w}"), w, h)?;
            let (size, n) = host.read_entity(&view, |s| {
                let p = s.builds().unwrap();
                (p.size, p.len())
            });
            let last = host.window().element_bounds(&("build-item", size.min(n) - 1).into()).unwrap();
            let next = host.window().element_bounds(&"build-next".into()).unwrap();
            assert!(last.origin.y + last.size.y <= next.origin.y);
            if n > size {
                click(&mut host, "build-next".into())?;
                assert_eq!(host.read_entity(&view, |s| s.builds().unwrap().selected()), size);
                click(&mut host, "build-prev".into())?;
            }
            click(&mut host, ("build-item", n.min(size) - 1).into())?;
            snap(&mut host, &format!("unavailable-{code}-{w}"), w, h)?;
            assert!(host.window().element_bounds(&"build-export".into()).is_none());
            click(&mut host, ("build-tab", 0).into())?;
            click(&mut host, ("build-item", 0).into())?;
            snap(&mut host, &format!("platform-{code}-{w}"), w, h)?;
            let r = host.window().element_bounds(&"build-export".into()).unwrap();
            assert!(
                r.origin.x >= 0.
                    && r.origin.y >= 0.
                    && r.origin.x + r.size.x <= w as f32
                    && r.origin.y + r.size.y <= h as f32
            );
        }
    }
    let draft = root.join("game.md");
    fs::write(&draft, "modified outside the editor")?;
    click(&mut host, "build-export".into())?;
    ready(&mut host)?;
    assert!(host.read_entity(&view, |s| s.builds().unwrap().problem.is_some()));
    assert!(!root.join("Builds").exists());
    fs::write(&draft, &original)?;
    click(&mut host, "build-refresh".into())?;
    ready(&mut host)?;
    click(&mut host, "build-export".into())?;
    ready(&mut host)?;
    host.read_entity(&view, |s| {
        let p = s.builds().unwrap();
        assert!(p.records && p.detail, "{:?}", p.problem);
        assert_eq!(p.record().unwrap().target, "web");
    });
    click(&mut host, "build-verify".into())?;
    ready(&mut host)?;
    let path = host.read_entity(&view, |s| s.builds().unwrap().verified.clone()).unwrap();
    for (lang, code) in [(Language::Chinese, "zh"), (Language::English, "en")] {
        i18n::select(lang)?;
        for (w, h) in [(1320, 816), (1100, 704), (704, 1100), (390, 844)] {
            host.resize(w, h, 1.)?;
            click(&mut host, ("build-tab", 1).into())?;
            click(&mut host, ("build-item", 0).into())?;
            click(&mut host, "build-verify".into())?;
            ready(&mut host)?;
            snap(&mut host, &format!("artifact-{code}-{w}"), w, h)?;
            for id in ["build-verify", "build-locate"] {
                let r = host.window().element_bounds(&id.into()).unwrap();
                assert!(
                    r.origin.x >= 0.
                        && r.origin.y >= 0.
                        && r.origin.x + r.size.x <= w as f32
                        && r.origin.y + r.size.y <= h as f32
                );
            }
        }
    }
    fs::write(path, "damaged")?;
    click(&mut host, "build-verify".into())?;
    ready(&mut host)?;
    assert!(host.read_entity(&view, |s| s.builds().unwrap().problem.is_some()
        && s.builds().unwrap().verified.is_none()));
    host.resize(1100, 704, 1.)?;
    click(&mut host, "build-back".into())?;
    ready(&mut host)?;
    click(&mut host, ("ws-tool", Module::Design as usize).into())?;
    assert!(!host.read_entity(&view, |s| s.in_workspace()));
    snap(&mut host, "workspace-design", 1100, 704)?;
    // Close immediately after starting an export from a tool's menu.
    // The normal close path drains this job without launching a file manager.
    click(&mut host, "package".into())?;
    click(&mut host, ("option", 1).into())?;
    host.update_entity(&view, |s, _| -> Result<()> {
        assert!(s.build_pending && s.busy.is_some());
        s.wait_for_editor_build()?;
        assert!(!s.build_pending && s.busy.is_none());
        let builds = workfile::build_center::history(&s.lib)?;
        assert_eq!(builds.items.len(), 2);
        let record = &builds.items[0];
        assert_eq!(record.target, "web");
        workfile::build_center::verify(&s.lib, &record.id, Some(record))?;
        let (tx, rx) = std::sync::mpsc::channel();
        drop(tx);
        s.busy = Some((rx, Instant::now()));
        s.wait_for_editor_build()?;
        assert!(s.busy.is_some(), "Closing must not wait for unrelated jobs");
        s.busy = None;
        Ok(())
    })?;
    click(&mut host, "workbench".into())?;
    ready(&mut host)?;
    click(&mut host, ("ws-filter", 3).into())?;
    assert_eq!(host.read_entity(&view, |s| s.workspace.as_ref().unwrap().visible.len()), 29);
    let script = root.join("web/scene.js");
    fs::rename(&script, root.join("web/hidden.js"))?;
    click(&mut host, "ws-refresh".into())?;
    ready(&mut host)?;
    click(&mut host, "ws-checks".into())?;
    snap(&mut host, "workspace-issues", 1100, 704)?;
    click(&mut host, ("ws-problem", 0).into())?;
    assert_eq!(
        host.read_entity(&view, |s| s.workspace.as_ref().unwrap().current().unwrap().path.clone()),
        "web.json"
    );
    fs::rename(root.join("web/hidden.js"), script)?;
    host.update_entity(&view, |s, cx| {
        cx.notify();
        s.workspace_import(&root.join("textures/wing.png"))
    })?;
    ready(&mut host)?;
    host.read_entity(&view, |s| {
        let ws = s.workspace.as_ref().unwrap();
        assert!(ws.media(ws.current().unwrap()).is_some());
    });
    snap(&mut host, "workspace-image", 1100, 704)?;
    click(&mut host, "ws-open".into())?;
    assert!(host.read_entity(&view, |s| !s.in_workspace() && s.mode == 1 && s.current == "wing.png"));
    click(&mut host, "workbench".into())?;
    ready(&mut host)?;
    let saved = root.join(".forge/Preview.html");
    fs::write(&saved, "unchanged")?;
    let meta = root.join("nova.json");
    let original = fs::read(&meta)?;
    let mut updated: serde_json::Value = serde_json::from_slice(&original)?;
    updated["projectId"] = serde_json::json!("different");
    fs::write(&meta, updated.to_string())?;
    host.read_entity(&view, |s| {
        assert!(crate::portable::preview(&s.lib, false).is_err());
        assert!(s.lib.clone().lock().is_err());
        assert!(crate::design::change_dimension(&s.lib, "2D").is_err());
    });
    assert_eq!(fs::read_to_string(&saved)?, "unchanged");
    fs::write(&meta, original)?;
    // A replacement directory with an identical project ID is still a different destination.
    let survival = dir.join("survival");
    manage::create(&survival, "survival", None)?;
    host.update_entity(&view, |s, cx| {
        cx.notify();
        s.switch_project(Library::open(&survival, false)?)
    })?;
    ready(&mut host)?;
    click(&mut host, "run-game".into())?;
    click(&mut host, "survival-edit".into())?;
    click(&mut host, ("survival-tune", 1).into())?;
    click(&mut host, "survival-apply".into())?;
    assert_eq!(crate::survival::Config::load(&Library::at(survival.clone()))?.speed, 310.);
    let blocked = survival.join("Builds");
    fs::write(&blocked, b"do not overwrite")?;
    click(&mut host, "survival-edit".into())?;
    click(&mut host, "survival-export".into())?;
    ready(&mut host)?;
    host.read_entity(&view, |s| {
        let g = s.arena.as_ref().unwrap();
        assert!(!s.build_pending && !g.editing && g.message.contains("Builds"));
    });
    assert_eq!(fs::read(&blocked)?, b"do not overwrite");
    fs::remove_file(&blocked)?;
    click(&mut host, "survival-edit".into())?;
    click(&mut host, ("survival-tune", 1).into())?;
    click(&mut host, "survival-export".into())?;
    snap(&mut host, "survival-building", 1100, 704)?;
    host.update_entity(&view, |s, _| -> Result<()> {
        assert!(s.build_pending && s.busy.is_some());
        s.survival_key(winit::keyboard::KeyCode::Escape, true, false);
        assert!(s.arena.as_ref().unwrap().editing);
        s.wait_for_editor_build()?;
        let history = workfile::build_center::history(&s.lib)?;
        assert_eq!(history.items.len(), 1);
        let record = &history.items[0];
        assert_eq!(record.settings.as_ref().unwrap()["speed"], 330.);
        workfile::build_center::verify(&s.lib, &record.id, Some(record))?;
        assert_eq!(crate::survival::Config::load(&s.lib)?.speed, 310.);
        s.survival_key(winit::keyboard::KeyCode::Escape, true, false);
        Ok(())
    })?;
    let moved = dir.join("original-survival");
    fs::rename(&survival, &moved)?;
    manage::copy(&Library::open(&moved, false)?, &survival, "backup", None)?;
    let saved = fs::read(survival.join("survival.json"))?;
    click(&mut host, "survival-edit".into())?;
    click(&mut host, ("survival-tune", 1).into())?;
    click(&mut host, "survival-apply".into())?;
    assert_eq!(fs::read(survival.join("survival.json"))?, saved);
    host.update_entity(&view, |s, _| -> Result<()> {
        assert!(s.save_survival().is_err());
        assert!(crate::star_pack::pack(&s.lib, &s.arena.as_ref().unwrap().cfg).is_err());
        assert!(!survival.join("Builds").exists());
        s.survival_key(winit::keyboard::KeyCode::Escape, true, false);
        assert!(s.in_workspace() && s.workspace()?.index.is_none());
        Ok(())
    })?;
    let battle = dir.join("battle");
    manage::create(&battle, "2D", None)?;
    host.update_entity(&view, |s, cx| {
        cx.notify();
        s.switch_project(Library::open(&battle, false)?)
    })?;
    ready(&mut host)?;
    // Simulate the completed browser worker. A late result must select the new
    // file and paginate inside the audio filter, even when it is on page two.
    fs::create_dir_all(battle.join("audio"))?;
    for i in 1..=13 {
        fs::write(battle.join(format!("audio/sfx-{i:03}.m4a")), include_bytes!("../audio/pulse.m4a"))?;
    }
    host.update_entity(&view, |s, _| {
        let (tx,rx) = mpsc::channel();
        s.busy = Some((rx,Instant::now()));
        tx.send(Ok(serde_json::json!({"provider":"Google Flow","kind":"sfx","key":"sfx-013","file":"audio/sfx-013.m4a"}))).unwrap();
    });
    ready(&mut host)?;
    snap(&mut host, "flow-selected", 1100, 704)?;
    host.read_entity(&view, |s| {
        let ws = s.workspace.as_ref().unwrap();
        assert_eq!(ws.filter, Some(Kind::Audio));
        assert_eq!(ws.current().unwrap().path, "audio/sfx-013.m4a");
        assert!(ws.selected >= ws.page_size);
    });
    click(&mut host, ("ws-files", 0).into())?;
    snap(&mut host, "flow-list", 1100, 704)?;
    let size = host.read_entity(&view, |s| s.workspace.as_ref().unwrap().page_size);
    let last = host.window().element_bounds(&("ws-resource", size - 1).into()).unwrap();
    let next = host.window().element_bounds(&("ws-files", 1).into()).unwrap();
    assert!(last.origin.y + last.size.y <= next.origin.y);
    click(&mut host, "run-game".into())?;
    assert!(host.read_entity(&view, |s| s.return_mode.is_some() && !s.in_workspace()));
    host.update_entity(&view, |s, cx| {
        cx.notify();
        crate::desktop::key(s, &Key::Named(NamedKey::Escape), None, ModifiersState::empty())
    })?;
    assert!(host.read_entity(&view, |s| s.in_workspace()));
    click(&mut host, ("ws-tool", Module::Battle as usize).into())?;
    assert!(host.read_entity(&view, |s| s.mode == 3 && s.workspace.is_none()));
    click(&mut host, "workbench".into())?;
    ready(&mut host)?;
    click(&mut host, "run-game".into())?;
    let path = battle.join("nova.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    manifest["projectId"] = serde_json::json!("another-project");
    fs::write(&path, manifest.to_string())?;
    fs::write(battle.join("game.md"), "changed")?;
    host.update_entity(&view, |s, _| -> Result<()> {
        assert!(s.return_mode.is_some());
        s.last_scan = Instant::now() - Duration::from_secs(2);
        s.tick()?;
        assert!(s.check_workspace().is_err());
        assert!(s.stop_game().is_err());
        assert!(s.in_workspace() && s.workspace()?.index.is_none());
        assert!(s.workspace_import(&root.join("textures/wing.png")).is_err());
        assert!(s.show_workspace().is_err());
        assert!(!battle.join("wing.png").exists());
        Ok(())
    })?;
    Ok(())
}
