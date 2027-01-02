use super::*;
use crate::{
    i18n::{self, Language},
    tools,
};
use jian_ui::{ElementId, WgpuWindowHost};
use std::time::{Duration, Instant};

#[test]
fn project_center_controls() -> Result<()> {
    if std::env::var_os("NOVA_CENTER_FIXTURE").is_none() {
        let root = std::env::temp_dir().join(format!("nova-center-{}", library::stamp()));
        fs::create_dir_all(&root)?;
        let result = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "center::tests::project_center_controls", "--nocapture"])
            .env("OP_NOVA_HOME", &root)
            .env("NOVA_CENTER_FIXTURE", &root)
            .env("HOME", &root)
            .env("USERPROFILE", &root)
            .output()?;
        fs::remove_dir_all(&root)?;
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        return Ok(());
    }
    assert_eq!(std::env::var_os("NOVA_CENTER_FIXTURE"), std::env::var_os("OP_NOVA_HOME"));
    let tmp = tools::support();
    i18n::select(Language::English)?;
    let mut app = Nova::landing()?;
    assert!(!library::default_dir().exists());
    // A 0.5 user may have created projects without ever opening Design Lab.
    let documents = library::home().join("Documents");
    let previous = documents.join("OP Nova/Projects");
    assert_eq!(default_parent(), documents.join("Station Cat/Projects"));
    fs::create_dir_all(&previous)?;
    assert_eq!(default_parent(), previous);
    assert_eq!(library::default_dir(), documents.join("Station Cat/设计实验室"));
    app.title_inset = 78.;
    let mut host = WgpuWindowHost::new_offscreen(1100, 704, 1.)?;
    let view = host.new_entity(|_| app);
    host.mount_root_view(&view);
    let click = |host: &mut WgpuWindowHost, id: ElementId| -> Result<()> {
        let _ = host.render_offscreen_rgba8()?;
        let bounds = host.window().element_bounds(&id).unwrap_or_else(|| panic!("Missing {id:?}"));
        assert!(host.click(bounds.origin + bounds.size * 0.5), "Failed click {id:?}");
        Ok(())
    };
    let snap = |host: &mut WgpuWindowHost, name: &str, w: u32, h: u32| -> Result<()> {
        let (_, pixels) = host.render_offscreen_rgba8()?;
        if let Ok(root) = std::env::var("OP_NOVA_QA") {
            fs::create_dir_all(&root)?;
            image::save_buffer(format!("{root}/{name}.png"), &pixels, w, h, image::ColorType::Rgba8)?;
        }
        Ok(())
    };
    let submit = |host: &mut WgpuWindowHost| -> Result<()> {
        click(host, "center-submit".into())?;
        let start = Instant::now();
        loop {
            if host.update_entity(&view, |s, cx| {
                cx.notify();
                s.tick()
            })? {
                break;
            }
            ensure!(start.elapsed() < Duration::from_secs(25), "Timed out");
            std::thread::sleep(Duration::from_millis(15));
        }
        Ok(())
    };
    let name = |host: &mut WgpuWindowHost, text: &str| -> Result<()> {
        click(host, "center-name".into())?;
        host.update_entity(&view, |s, cx| {
            s.type_str(text);
            cx.notify();
        });
        Ok(())
    };
    let nav = |host: &mut WgpuWindowHost| -> Result<()> {
        click(host, "project".into())?;
        click(host, ("option", 0).into())
    };

    snap(&mut host, "center-empty", 1100, 704)?;
    for (w, h) in [(1100, 704), (390, 844)] {
        host.resize(w, h, 1.)?;
        for language in ["en", "zh"] {
            if i18n::english() != (language == "en") {
                click(&mut host, "center-language".into())?;
            }
            snap(&mut host, &format!("empty-{language}-{w}"), w, h)?;
            click(&mut host, "studio-settings".into())?;
            click(&mut host, "prefs-notes".into())?;
            assert!(
                host.read_entity(&view, |s| s.preferences == Some(crate::studio::Preferences::Releases))
            );
            click(&mut host, "prefs-back".into())?;
            assert!(host.read_entity(&view, |s| s.center.is_some() && s.preferences.is_none()));
            assert!(!library::default_dir().exists());
            let _ = host.render_offscreen_rgba8()?;
            for id in 1..=5 {
                let r = host.window().element_bounds(&("starter", id).into()).unwrap();
                assert!(r.origin.y + r.size.y <= h as f32 && r.origin.x + r.size.x <= w as f32);
            }
            click(&mut host, ("starter", 5).into())?;
            assert_eq!(
                host.read_entity(&view, |s| s.center.as_ref().unwrap().form.as_ref().unwrap().template),
                5
            );
            click(&mut host, "center-cancel".into())?;
        }
    }
    host.resize(1100, 704, 1.)?;
    click(&mut host, "center-language".into())?;
    click(&mut host, ("starter", 3).into())?;
    assert_eq!(host.read_entity(&view, |s| s.center.as_ref().unwrap().form.as_ref().unwrap().template), 3);
    name(&mut host, "地堡 05")?;
    snap(&mut host, "center-create", 1100, 704)?;
    submit(&mut host)?;
    let first = host.read_entity(&view, |s| s.lib.clone());
    assert!(first.0.join("content/bunker.json").is_file());
    let id = workfile::manifest(&first)?.unwrap().project_id;
    nav(&mut host)?;
    click(&mut host, "center-pin".into())?;
    assert!(recent::load()?[0].favorite);
    click(&mut host, "center-rename".into())?;
    name(&mut host, "新地堡")?;
    submit(&mut host)?;
    assert_eq!(workfile::manifest(&first)?.unwrap().name, "新地堡");
    assert!(recent::load()?[0].favorite);
    click(&mut host, "center-check".into())?;
    click(&mut host, "center-backup".into())?;
    name(&mut host, "backup")?;
    submit(&mut host)?;
    assert_eq!(workfile::manifest(&Library::at(first.0.with_file_name("backup")))?.unwrap().project_id, id);
    click(&mut host, "center-copy".into())?;
    name(&mut host, "copy")?;
    submit(&mut host)?;
    let second = host.read_entity(&view, |s| s.lib.clone());
    assert_ne!(workfile::manifest(&second)?.unwrap().project_id, id);
    nav(&mut host)?;
    click(&mut host, "center-forget".into())?;
    assert!(second.0.join("game.json").is_file() && recent::load()?.len() == 1);
    let original = crate::demo::station(&tmp)?;
    host.update_entity(&view, |s, cx| {
        cx.notify();
        s.switch_project(original.clone())
    })?;
    nav(&mut host)?;
    click(&mut host, "center-upgrade".into())?;
    name(&mut host, "upgraded")?;
    submit(&mut host)?;
    assert!(!original.0.join("nova.json").exists());
    assert!(tmp.join("upgraded/nova.json").is_file());

    for i in 0..11 {
        let p = tmp.join(format!("folder-{i:02}"));
        let title = format!("Workshop {i:02}  ·  星际探索");
        manage::create(&p, "blank", Some(&title))?;
        recent::record(&Library::at(p))?;
    }
    nav(&mut host)?;
    // Other project windows just added eleven more recent projects. The
    // selection follows the current one, which may now be on a later page.
    let _ = host.render_offscreen_rgba8()?;
    for _ in 0..4 {
        if host.read_entity(&view, |s| s.center.as_ref().unwrap().selected == 0) {
            break;
        }
        click(&mut host, "center-prev".into())?;
    }
    for (width, height) in [(1100, 704), (704, 1100), (450, 704), (390, 844)] {
        host.resize(width, height, 1.)?;
        for language in ["en", "zh"] {
            let english = language == "en";
            if i18n::english() != english {
                click(&mut host, "center-language".into())?;
            }
            assert_eq!(i18n::english(), english);
            snap(&mut host, &format!("center-{language}-{width}"), width, height)?;
            let size = host.read_entity(&view, |s| s.center.as_ref().unwrap().page_size);
            let mut last = 0.;
            for i in 0..size {
                let r = host.window().element_bounds(&("center-item", i).into()).unwrap();
                assert!(r.origin.y >= last && r.size.y > 40.);
                last = r.origin.y + r.size.y;
            }
            for id in [
                "center-open",
                "center-check",
                "center-pin",
                "center-backup",
                "center-rename",
                "center-copy",
                "center-forget",
            ] {
                let r = host.window().element_bounds(&id.into()).unwrap();
                assert!(
                    r.origin.y >= last
                        && r.origin.y + r.size.y <= height as f32
                        && r.origin.x >= 0.
                        && r.origin.x + r.size.x <= width as f32,
                    "{id} {r:?}"
                );
            }
            click(&mut host, "center-next".into())?;
            assert_eq!(host.read_entity(&view, |s| s.center.as_ref().unwrap().selected), size);
            click(&mut host, "center-prev".into())?;
            click(&mut host, "center-new".into())?;
            click(&mut host, ("center-template", 1).into())?;
            click(&mut host, ("center-template", 5).into())?;
            assert_eq!(
                host.read_entity(&view, |s| s.center.as_ref().unwrap().form.as_ref().unwrap().name.clone()),
                if english { "Harbor Shift" } else { "潮汐港" }
            );
            snap(&mut host, &format!("create-{language}-{width}"), width, height)?;
            let last = host.window().element_bounds(&("center-template", 5).into()).unwrap();
            let input = host.window().element_bounds(&"center-name".into()).unwrap();
            assert!(
                last.origin.x + last.size.x <= input.origin.x
                    || last.origin.y + last.size.y <= input.origin.y
            );
            let browse = host.window().element_bounds(&"center-browse".into()).unwrap();
            let submit = host.window().element_bounds(&"center-submit".into()).unwrap();
            assert!(browse.origin.y + browse.size.y <= submit.origin.y);
            click(&mut host, "center-cancel".into())?;
        }
    }
    host.resize(1100, 704, 1.)?;
    click(&mut host, "center-open".into())?;
    assert_eq!(host.read_entity(&view, |s| s.lib.0.clone()), first.0);
    nav(&mut host)?;
    host.update_entity(&view, |s, _| -> Result<()> {
        let mods = ModifiersState::empty();
        crate::desktop::key(s, &Key::Character("n".into()), None, ModifiersState::CONTROL)?;
        crate::desktop::key(s, &Key::Named(NamedKey::Backspace), None, mods)?;
        s.type_str("新中文工程");
        crate::desktop::key(s, &Key::Named(NamedKey::Backspace), None, mods)?;
        assert_eq!(s.center.as_ref().unwrap().form.as_ref().unwrap().name, "新中文工");
        s.composing = "输入".into();
        crate::desktop::key(s, &Key::Named(NamedKey::Enter), None, mods)?;
        assert!(s.center.as_ref().unwrap().worker.is_none());
        crate::desktop::key(s, &Key::Named(NamedKey::Escape), None, mods)?;
        assert!(s.center.as_ref().unwrap().form.is_none());
        Ok(())
    })?;
    let before = recent::load()?.into_iter().find(|r| r.path == first.0).unwrap();
    fs::rename(&first.0, first.0.with_file_name("moved"))?;
    assert!(before.resolve().is_err() && !first.0.exists());
    manage::create(&first.0, "blank", None)?;
    assert!(before.resolve().is_err());
    click(&mut host, "center-leave".into())?;
    assert!(host.read_entity(&view, |s| s.center.is_some() && s.alert));
    assert!(
        host.update_entity(&view, |s, _| s.center_key(
            &Key::Named(NamedKey::Escape),
            None,
            ModifiersState::empty()
        ))
        .is_err()
    );
    assert!(!recent::record(&first)?.iter().find(|r| r.path == first.0).unwrap().favorite);
    host.update_entity(&view, |s, cx| {
        cx.notify();
        s.switch_project(original.clone())
    })?;
    nav(&mut host)?;
    fs::rename(&original.0, tmp.join("old"))?;
    let replacement = crate::demo::station(&tmp)?;
    fs::rename(&replacement.0, &original.0)?;
    assert!(host.update_entity(&view, |s, _| s.center_open()).is_err());
    assert!(host.update_entity(&view, |s, _| s.leave_center()).is_err());
    fs::rename(&original.0, tmp.join("other"))?;
    fs::create_dir(&original.0)?;
    assert!(host.update_entity(&view, |s, _| s.center_open()).is_err());
    assert_eq!(fs::read_dir(&original.0)?.count(), 0);
    Ok(())
}

#[test]
fn project_folder_names_are_single_portable_components() {
    for bad in ["", ".", "..", ".env", "name.", "a/b", "a:b", "LPT1.op", "nul", "CON.txt", "abc?", "a\\b"] {
        assert!(check_folder(bad).is_err(), "{bad}");
    }
    assert!(check_folder("四号地堡 0.5").is_ok());
}
