//! Package the real-time runtime on its host desktop, with no project or account data.
use crate::i18n::tr;
use crate::{
    library::{Library, stamp},
    survival::Config,
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn game_resources(exe: &Path) -> Option<PathBuf> {
    if !matches!(exe.file_stem()?.to_str()?, "NovaSurvivor" | "NovaGame") {
        return None;
    }
    Some(exe.parent()?.join(if cfg!(target_os = "macos") { "../Resources" } else { "Resources" }))
}
pub fn pack(lib: &Library, config: &Config) -> Result<PathBuf> {
    lib.verify_opened()?;
    if crate::workfile::manifest(lib)?.is_some() {
        let info = crate::workfile::build_center::export(
            lib,
            std::env::consts::OS,
            crate::workfile::build_center::Options { survival: Some(config), ..Default::default() },
        )?;
        return Ok(info["path"].as_str().context("No output path")?.into());
    }
    assemble(lib, config)
}
pub(crate) fn assemble(lib: &Library, config: &Config) -> Result<PathBuf> {
    lib.verify_opened()?;
    if let Some(meta) = crate::workfile::manifest(lib)? {
        ensure!(meta.allows(std::env::consts::OS), "Desktop build disabled in nova.json");
    }
    bundle(lib, "NovaSurvivor", tr("星潮突围", "Star Surge"), |resources| {
        fs::write(resources.join("survival.json"), serde_json::to_vec_pretty(config)?)?;
        Ok(())
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Project {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<crate::runtime::Identity>,
    pub game: crate::play::Game,
    pub art: std::collections::BTreeMap<String, String>,
}
pub fn prototype(lib: &Library, plan: crate::design::Plan) -> Result<PathBuf> {
    let game = plan.game.context("请先生成游戏")?;
    game.validate(lib)?;
    let title = plan.title;
    let filename = title.chars().filter(|c| c.is_alphanumeric() || *c == '-').take(32).collect::<String>();
    let name = if filename.is_empty() { "Nova Game" } else { &filename };
    let manifest = crate::workfile::manifest(lib)?;
    let runtime = manifest.as_ref().map(crate::runtime::Identity::from);
    let mut data = Project { title, runtime, game, art: crate::project::art(lib)? };
    // Only ship artwork referenced by the runtime. Never copy prompts or the workspace.
    let entries = lib.list()?;
    let workbench = manifest.is_some();
    data.art.retain(|k, _| {
        crate::project::valid_role(k)
            && (workbench
                || matches!(data.game, crate::play::Game::Script { .. })
                || plan.tasks.iter().any(|t| crate::project::role(t) == k))
    });
    bundle(lib, "NovaGame", name, |resources| {
        for (k, v) in &mut data.art {
            ensure!(entries.iter().any(|e| e.file == *v), "缺少素材 {v}");
            let src = lib.path(v)?;
            let ext = src.extension().and_then(|s| s.to_str()).context("无效素材")?;
            *v = format!("art-{k}.{ext}");
            fs::copy(src, resources.join(v))?;
        }
        if workbench && matches!(data.game, crate::play::Game::Script { .. }) {
            crate::audio::Bank::discover(lib)?.copy_to(resources)?;
        }
        fs::write(resources.join("project.json"), serde_json::to_vec(&data)?)?;
        Ok(())
    })
}

fn bundle(
    lib: &Library,
    stem: &str,
    title: &str,
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let dir = lib.0.join("Builds").join(format!("{stem}-{}", stamp()));
    let exe = std::env::current_exe()?;
    let app = dir.join(format!("{title}.app"));
    let game = if cfg!(target_os = "macos") {
        app.join("Contents/MacOS").join(stem)
    } else {
        dir.join(format!("{stem}{}", std::env::consts::EXE_SUFFIX))
    };
    lib.verify_opened()?;
    fs::create_dir_all(game.parent().unwrap())?;
    let resources = game_resources(&game).unwrap();
    fs::create_dir_all(&resources)?;
    write(&resources)?;
    fs::write(resources.join("LICENSE"), include_bytes!("../LICENSE"))?;
    fs::write(resources.join("THIRD_PARTY_NOTICES.txt"), include_bytes!("../THIRD_PARTY_NOTICES.txt"))?;
    for name in ["LICENSE-Jian", "LICENSE-OP", "Nova.icns"] {
        let file = exe
            .parent()
            .unwrap()
            .join(if cfg!(target_os = "macos") { "../Resources" } else { "Resources" })
            .join(name);
        if file.is_file() {
            fs::copy(file, resources.join(name))?;
        }
    }
    lib.verify_opened()?;
    fs::copy(&exe, &game)?;
    if cfg!(target_os = "macos") {
        let manifest = crate::workfile::manifest(lib)?;
        let version = manifest.as_ref().map(|m| {
            let number = crate::package::apple_version(&m.version);
            format!("<key>CFBundleShortVersionString</key><string>{number}</string><key>CFBundleVersion</key><string>1</string>")
        }).unwrap_or_default();
        let identifier = if manifest.is_some() {
            crate::package::bundle_id(lib, title)?
        } else if stem == "NovaGame" {
            "studio.opnova.project".into()
        } else {
            "studio.opnova.starsurge".into()
        };
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{identifier}</string>{version}
<key>CFBundleExecutable</key><string>{stem}</string>
<key>CFBundleIconFile</key><string>Nova.icns</string>
<key>CFBundleName</key><string>{}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>14.0</string>
</dict></plist>"#,
                title
            ),
        )?;
        let result = std::process::Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app)
            .status()?;
        ensure!(result.success(), tr("游戏临时签名失败", "Ad hoc signing failed"));
        return Ok(app);
    }
    let archive = dir.join(format!("{stem}.zip"));
    let mut zip = zip::ZipWriter::new(fs::File::create_new(&archive)?);
    let mut files = vec![game.clone()];
    for entry in fs::read_dir(&resources)? {
        let entry = entry?;
        if entry.file_name() == "audio" && entry.file_type()?.is_dir() {
            for audio in fs::read_dir(entry.path())? {
                let audio = audio?;
                ensure!(audio.file_type()?.is_file(), "Invalid packaged audio");
                files.push(audio.path());
            }
        } else {
            ensure!(entry.file_type()?.is_file(), "Invalid packaged file");
            files.push(entry.path());
        }
    }
    for file in files {
        let name = file
            .strip_prefix(&dir)?
            .to_str()
            .context(tr("无效文件名", "Invalid filename"))?
            .replace('\\', "/");
        zip.start_file(
            name,
            zip::write::SimpleFileOptions::default().unix_permissions(if file == game {
                0o755
            } else {
                0o644
            }),
        )?;
        std::io::copy(&mut fs::File::open(file)?, &mut zip)?;
    }
    zip.finish()?;
    Ok(archive)
}
