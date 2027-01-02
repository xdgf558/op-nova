//! Resolve only the assets a game actually uses, retaining shared geometry for portable targets.
use crate::i18n::tr;
use crate::{
    battle::{self, Rules},
    library::Library,
    package,
};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use jian_ui::scene3d::{Object3d, Vec3};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod web;

pub enum Content {
    Picture(Vec<u8>),
    Model(Vec<Object3d>),
}
pub struct Scene<'a> {
    pub title: &'a str,
    pub script: Option<&'a Rules>,
    pub rows: Vec<[i32; 10]>,
    pub solution: Vec<usize>,
    pub files: Vec<(String, Content)>,
    pub refs: Vec<usize>,
    pub flat: bool,
}
impl<'a> Scene<'a> {
    fn load(lib: &Library, title: &'a str, script: Option<&'a Rules>) -> Result<Self> {
        let flat = crate::design::flat(lib);
        let mut scene =
            Self { title, script, files: vec![], refs: vec![], flat, rows: vec![], solution: vec![] };
        let mut keys = vec![];
        let mut append =
            |name: &str, file: &str, image: bool, enemy: bool, background: bool| -> Result<()> {
                let key = (file.to_owned(), file.is_empty() && enemy, background);
                if let Some(n) = keys.iter().position(|k| *k == key) {
                    scene.refs.push(n);
                    return Ok(());
                }
                let asset = if image {
                    let bytes = if !file.is_empty() {
                        fs::read(lib.path(file)?)?
                    } else if background {
                        include_bytes!("../assets/arena.png").to_vec()
                    } else {
                        battle::sprite(enemy).to_vec()
                    };
                    jian_ui::scene3d::decode_texture(&bytes).map_err(anyhow::Error::msg)?;
                    Content::Picture(bytes)
                } else {
                    let objects = if crate::imported::external(file) {
                        crate::imported::load(&fs::read(lib.path(file)?)?)?.pieces
                    } else {
                        op_editor_ui::widgets::model3d::scene(&battle::actor(lib, file, enemy)?, 1., 0.)
                            .objects
                    };
                    ensure!(
                        !objects.is_empty(),
                        tr_format!("模型 {name} 没有可见部件", "Model {name} has no visible parts")
                    );
                    Content::Model(objects)
                };
                scene.refs.push(keys.len());
                keys.push(key);
                scene.files.push((name.to_owned(), asset));
                Ok(())
            };
        if let Some(r) = script {
            let graph = r.compile()?;
            ensure!(!graph.path.is_empty(), tr("当前关卡无法通关", "This battle has no winning path"));
            scene.solution = graph.path;
            scene.rows = graph.rows;
            append(tr("背景", "Background"), &r.background, true, false, true)?;
            append(&r.hero, if flat { &r.sprite } else { &r.model }, flat, false, false)?;
            for e in &r.waves {
                append(&e.name, if flat { &e.sprite } else { &e.model }, flat, true, false)?;
            }
        } else {
            for item in lib.list()? {
                append(&item.name, &item.file, item.image, false, false)?
            }
        }
        Ok(scene)
    }
}
pub fn build(
    lib: &Library,
    dir: &Path,
    target: &str,
    title: &str,
    bundle: &str,
    script: Option<&Rules>,
    appid: Option<&str>,
) -> Result<Value> {
    let scene = Scene::load(lib, title, script)?;
    let (result, folder) = match target {
        "windows" | "linux" => (crate::native_export::build(&scene, dir, target == "linux")?, None),
        "wechat" | "web" => {
            let (path, folder) = javascript(&scene, dir, target == "wechat", appid)?;
            (path, Some(folder))
        }
        _ => anyhow::bail!(tr("未知平台", "Unknown platform")),
    };
    let info = json!({"path":result,"folder":folder,"name":title,"target":target,"bundle":bundle,"assets":scene.files.len(),
        "battle":script.is_some(),"dimension":if scene.flat{"2D"}else{"3D"},"signing":if target=="windows"{"unsigned"}else{"none"},
        "bytes":result.metadata()?.len()});
    fs::write(dir.join("build.json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(info)
}

// Shapes are shared across all actors. Store each local vertex buffer once, then
// instance it using the original transform, inverse transpose and material per part.
fn compact(objects: &[Object3d], pool: &mut Vec<Vec<u8>>) -> Result<Value> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = -min;
    let mut pieces = vec![];
    let mut n = 0;
    for obj in objects {
        let mesh = &obj.mesh;
        let mut bytes = Vec::new();
        let count = mesh.positions().len();
        n += count;
        ensure!(n < 4_000_000, tr("场景过大", "Scene too large"));
        bytes.extend((count as u32).to_le_bytes());
        for (i, xyz) in mesh.positions().iter().enumerate() {
            let p = obj.transform.transform_point3((*xyz).into());
            min = min.min(p);
            max = max.max(p);
            for x in xyz {
                bytes.extend(x.to_le_bytes())
            }
            let normal = mesh.normals().map_or([0., 1., 0.], |norm| norm[i]);
            for v in normal {
                bytes.push((v.clamp(-1., 1.) * 127.).round() as i8 as u8)
            }
            let color = package::vertex_color(mesh, i);
            for v in color.to_array() {
                bytes.push((v.clamp(0., 1.) * 255.).round() as u8)
            }
            bytes.extend([0u8; 2]);
        }
        for &i in mesh.indices() {
            if count > 65535 {
                bytes.extend(i.to_le_bytes())
            } else {
                bytes.extend((i as u16).to_le_bytes())
            }
        }
        let id = match pool.iter().position(|b| *b == bytes) {
            Some(i) => i,
            None => {
                pool.push(bytes);
                pool.len() - 1
            }
        };
        let norm = obj.transform.inverse().transpose();
        ensure!(norm.is_finite(), tr("模型变换无效", "Invalid model transform"));
        let values = |v: &[f32]| v.iter().map(|x| (*x as f64 * 1e6).round() / 1e6).collect::<Vec<_>>();
        pieces.push(json!([
            id,
            values(&obj.transform.to_cols_array()),
            values(&norm.to_cols_array()),
            values(&[obj.color.r, obj.color.g, obj.color.b])
        ]));
    }
    Ok(
        json!({"center":((min+max)*0.5).to_array(),"radius":(max-min).max_element().max(0.01)*0.5,"parts":pieces}),
    )
}
fn photo(src: &[u8], mini: bool, background: bool, dim: u32) -> Result<(String, Vec<u8>)> {
    if !mini {
        return Ok((
            match image::guess_format(src)? {
                image::ImageFormat::Png => "png",
                image::ImageFormat::Jpeg => "jpeg",
                image::ImageFormat::WebP => "webp",
                _ => anyhow::bail!(tr("图片格式不支持", "Unsupported image format")),
            }
            .into(),
            src.to_vec(),
        ));
    }
    let raw = image::load_from_memory(src)?;
    let transparent = raw.color().has_alpha() && raw.to_rgba8().pixels().any(|p| p[3] != 255);
    let size = if background { dim * 2 } else { dim };
    let bitmap = if raw.width().max(raw.height()) > size { raw.thumbnail(size, size) } else { raw };
    let mut buf = vec![];
    if transparent {
        bitmap.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
        Ok(("png".into(), buf))
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 85).encode_image(&bitmap.to_rgb8())?;
        Ok(("jpg".into(), buf))
    }
}
fn javascript(scene: &Scene, dir: &Path, mini: bool, appid: Option<&str>) -> Result<(PathBuf, PathBuf)> {
    let base = if mini { "WeChat" } else { "Web" };
    let folder = dir.join(base);
    fs::create_dir_all(&folder)?;
    let mut pool = vec![];
    let mut files = vec![];
    for (name, asset) in &scene.files {
        let data = match asset {
            Content::Model(m) => compact(m, &mut pool)?,
            _ => json!({}),
        };
        files.push(json!({"name":name,"mesh":data}));
    }
    let shapes: Vec<_> = pool.iter().map(|b| STANDARD.encode(b)).collect();
    let mut data =
        json!({"title":scene.title,"rules":scene.script,"refs":scene.refs,"files":files,"shapes":shapes});
    fs::write(folder.join("runtime.js"), include_str!("../native/runtime.js"))?;
    if mini {
        let appid = appid
            .map(String::from)
            .or_else(|| std::env::var("OP_NOVA_WECHAT_APPID").ok())
            .or_else(|| std::env::var("FORGE_WECHAT_APPID").ok())
            .unwrap_or_default();
        ensure!(
            appid.is_empty()
                || (appid.starts_with("wx")
                    && appid.len() == 18
                    && appid[2..].chars().all(|c| c.is_ascii_hexdigit())),
            tr("微信 AppID 格式无效", "Invalid WeChat AppID")
        );
        fs::write(
            folder.join("project.config.json"),
            serde_json::to_vec_pretty(&json!({
                "appid":appid,"projectname":"Station-Cat","compileType":"miniprogram","miniprogramRoot":"./",
                "setting":{"es6":true,"minified":true,"urlCheck":true,"postcss":true,"enhance":true}
            }))?,
        )?;
        fs::write(folder.join("app.js"), "App({})\n")?;
        fs::write(
            folder.join("app.json"),
            serde_json::to_vec_pretty(&json!({"pages":["pages/play/play"],
                "window":{"navigationBarTitleText":scene.title,"navigationBarTextStyle":"white","navigationBarBackgroundColor":"#0b0e1d","backgroundColor":"#0b0e1d"},"style":"v2"
            }))?,
        )?;
        let page = folder.join("pages/play");
        fs::create_dir_all(&page)?;
        fs::write(page.join("play.js"), include_str!("../native/wechat/play.js"))?;
        fs::write(page.join("play.json"), r#"{"disableScroll":true}"#)?;
        fs::write(page.join("play.wxml"), include_str!("../native/wechat/play.wxml"))?;
        fs::write(page.join("play.wxss"), include_str!("../native/wechat/play.wxss"))?;
    } else {
        fs::write(folder.join("index.html"), include_str!("../native/browser/index.html"))?;
        fs::write(folder.join("screen.css"), include_str!("../native/browser/screen.css"))?;
        fs::write(folder.join("play.js"), include_str!("../native/browser/play.js"))?;
    }
    let mut size = 0;
    for dim in [624, 480, 344, 256] {
        size = 0;
        for (i, (_, asset)) in scene.files.iter().enumerate() {
            if let Content::Picture(bytes) = asset {
                let (ext, pixels) = photo(bytes, mini, i == 0 && scene.script.is_some(), dim)?;
                let url = if mini {
                    let name = format!("img{i}.{ext}");
                    fs::write(folder.join(&name), &pixels)?;
                    size += pixels.len();
                    format!("/{name}")
                } else {
                    format!("data:image/{ext};base64,{}", STANDARD.encode(pixels))
                };
                data["files"][i]["url"] = json!(url);
            }
        }
        let prefix = if mini { "module.exports=" } else { "window.OP_PROJECT=" };
        let script = format!(
            "{prefix}{};\n",
            serde_json::to_string(&data)?.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
        );
        size += script.len();
        fs::write(folder.join("project.js"), script)?;
        if !mini || size < 1_850_000 {
            break;
        }
    }
    ensure!(
        !mini || size < 1_850_000,
        tr_format!(
            "小程序数据约 {:.2} MiB，超过工坊的单包预算。请精简网格或减少大图。",
            "Mini Program exceeds the package budget at {:.2} MiB. Simplify meshes or reduce image sizes.",
            size as f64 / 1048576.
        )
    );
    let zip = dir.join(format!("{base}.zip"));
    crate::platform::zip_tree(&folder, &zip)?;
    Ok((zip, folder))
}

const PLAYER: &str = include_str!("../native/browser/script_player.js");

// Both F5 and a release use this same validated script order, asset resolution and boot data.
// F5 streams source assets straight into a single page and never produces a ZIP.
struct ScriptPage {
    head: String,
    tail: &'static str,
    scripts: Vec<(String, String)>,
    files: std::collections::BTreeMap<String, PathBuf>,
    audio_bank: Option<crate::audio::Bank>,
    assets: Value,
    boot: Value,
    code: String,
    content: Option<String>,
    preview: bool,
    dimension: &'static str,
}

fn script_page(lib: &Library, title: &str, program: &crate::program::Program) -> Result<ScriptPage> {
    program.check()?;
    script_data(lib, title, program, program.dimension()?, web::Manifest::load(&lib.0)?)
}

// Inspect the same assets, scripts, content and preload declarations as
// the exporter. The project script is never evaluated during preflight.
pub(crate) fn check_web(
    lib: &Library,
    program: &crate::program::Program,
    included: impl Fn(&Path) -> bool,
) -> Result<()> {
    program.check()?;
    let manifest = web::Manifest::load(&lib.0)?;
    if let Some(config) = &manifest {
        for name in config.declared_sources() {
            ensure!(
                included(Path::new(&name)),
                tr_format!("找不到或未纳入工程的 Web 文件 {name}", "Missing or excluded Web source {name}")
            );
        }
    }
    script_data(lib, "", program, crate::design::dimension(lib), manifest)?;
    Ok(())
}
fn script_data(
    lib: &Library,
    title: &str,
    program: &crate::program::Program,
    dim: &'static str,
    manifest: Option<web::Manifest>,
) -> Result<ScriptPage> {
    let content = manifest.as_ref().map(|m| m.content_json(&lib.0)).transpose()?.flatten();
    let scripts = manifest.as_ref().map(|m| m.load_scripts(&lib.0)).transpose()?.unwrap_or_default();
    let mut files = std::collections::BTreeMap::new();
    let safe_title =
        title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let (head, tail) = include_str!("../native/browser/script_index.html")
        .split_once("<!-- NOVA_WEB_SCRIPTS -->")
        .expect("script template insertion point");
    let head = head.replace("__NOVA_TITLE__", &safe_title);
    let mut images = serde_json::Map::new();
    let mut audio = serde_json::Map::new();

    let art_map = crate::project::art(lib)?;
    if !art_map.is_empty() {
        for (role, file) in art_map {
            if let Ok(src) = lib.path(&file)
                && src.is_file()
                && let Some(ext) = src.extension().and_then(|s| s.to_str())
                && matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp")
            {
                let out_name = format!("{role}.{ext}");
                crate::library::check(&out_name)?;
                files.insert(format!("assets/{out_name}"), src);
                images.insert(role, json!(format!("./assets/{out_name}")));
            }
        }
    }

    let mut models = serde_json::Map::new();
    let workbench = crate::workfile::manifest(lib)?;
    let audio_bank = workbench.as_ref().map(|_| crate::audio::Bank::discover(lib)).transpose()?;
    if let Some(bank) = &audio_bank {
        for (role, (name, _)) in &bank.files {
            audio.insert(role.clone(), json!(format!("./audio/{name}")));
        }
    }
    for (dir, extensions, entries) in [
        ("audio", &["ogg", "wav", "mp3", "m4a"][..], &mut audio),
        ("models", &["glb"][..], &mut models),
        ("textures", &["jpg", "jpeg", "png", "webp"][..], &mut images),
    ] {
        if dir == "audio" && workbench.is_some() {
            continue;
        }
        let source = lib.0.join(dir);
        if source.is_symlink() || !source.is_dir() {
            continue;
        }
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else { continue };
            if name.starts_with('.') || !entry.file_type()?.is_file() {
                continue;
            }
            let Some((stem, ext)) = name.rsplit_once('.') else { continue };
            if !extensions.iter().any(|expected| ext.eq_ignore_ascii_case(expected)) {
                continue;
            }
            if manifest.is_some()
                && let Some(previous) = entries.get(stem)
            {
                anyhow::bail!("资源名 {stem} 重复，{previous} 和 ./{dir}/{name} 不能共用同一标识");
            }
            files.insert(format!("{dir}/{name}"), path.clone());
            entries.insert(stem.to_owned(), json!(format!("./{dir}/{name}")));
        }
    }

    if let Some(m) = &manifest {
        m.check_preload(&images, &models)?;
    }
    let assets = json!({"images": images, "audio": audio, "models": models});
    let (w, h) = program.size();
    let mut cfg = json!({
        "title": title,
        "width": w,
        "height": h,
        "portrait": program.portrait,
        "dimension": dim,
    });
    if let Some(m) = &manifest {
        cfg["web"] = serde_json::to_value(m)?;
        if let Some(json) = &content {
            cfg["web"]["contentJson"] = Value::String(json.clone());
        }
    }
    if let Some(meta) = workbench {
        cfg["runtime"] = serde_json::to_value(crate::runtime::Identity::from(&meta))?;
    }
    Ok(ScriptPage {
        head,
        tail,
        scripts,
        files,
        audio_bank,
        assets,
        boot: cfg,
        code: program.code.clone(),
        content,
        preview: manifest.is_some_and(|m| m.preview),
        dimension: dim,
    })
}

impl ScriptPage {
    fn game(&self, preview: bool) -> Result<String> {
        let mut cfg = self.boot.clone();
        if let Some(runtime) = cfg.get_mut("runtime") {
            runtime["mode"] = json!(if preview { "preview" } else { "release" });
        }
        let guard = if self.scripts.is_empty() {
            ""
        } else {
            "if (!document.getElementById('err-box').hidden) return;\n"
        };
        Ok(format!(
            "(function(){{\n\"use strict\";\n{guard}window.__OP_NOVA_BOOT__({}, function(g){{\n{}\nreturn frame;\n}});\n}})();\n",
            serde_json::to_string(&cfg)?,
            self.code
        ))
    }
}

pub fn has_maps(lib: &Library) -> bool {
    web::Manifest::load(&lib.0).ok().flatten().is_some_and(|m| m.has_maps(&lib.0).unwrap_or(false))
}
pub(crate) fn check_content_edits(
    lib: &Library,
    edits: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let m = web::Manifest::load(&lib.0)?.ok_or_else(|| anyhow::anyhow!("Missing web.json"))?;
    m.check_edits(&lib.0, edits)
}

pub fn has_content(lib: &Library) -> Result<bool> {
    let Some(m) = web::Manifest::load(&lib.0)? else { return Ok(false) };
    m.load_scripts(&lib.0)?;
    m.content_json(&lib.0)?;
    Ok(m.has_content())
}

pub fn preview(lib: &Library, map: bool) -> Result<PathBuf> {
    lib.verify_opened()?;
    let doc = crate::design::Design::for_playback(lib)?;
    let plan = doc.playable().ok_or_else(|| anyhow::anyhow!(tr("请先生成游戏", "Create a game first")))?;
    let Some(crate::play::Game::Script { program }) = &plan.game else {
        anyhow::bail!("{}", tr("此项目不支持脚本预览", "Expected a script project"));
    };
    let root = lib.0.join(".forge");
    ensure!(root.is_dir() && !root.is_symlink(), "Invalid .forge directory");
    let dest = root.join(if map { "StationMap.html" } else { "Preview.html" });
    if map {
        let contents = web::Manifest::load(&lib.0)?.unwrap_or_default().content_json(&lib.0)?;
        let html = contents
            .as_deref()
            .map(web::editor_html)
            .transpose()?
            .flatten()
            .ok_or_else(|| anyhow::anyhow!(tr("内容包中没有地图", "No map in the content packs")))?;
        lib.verify_opened()?;
        crate::library::atomic(&dest, html.as_bytes())?;
    } else {
        let page = script_page(lib, &plan.title, program)?;
        lib.verify_opened()?;
        crate::library::atomic_write(&dest, |out| {
            page.write_preview(out)?;
            lib.verify_opened()
        })?;
    }
    Ok(dest)
}

pub fn build_script_web(
    lib: &Library,
    dir: &Path,
    title: &str,
    bundle: &str,
    program: &crate::program::Program,
) -> Result<Value> {
    let mut page = script_page(lib, title, program)?;
    let folder = dir.join("Web");
    fs::create_dir_all(&folder)?;
    let mut tags = String::new();
    for (name, code) in &page.scripts {
        let dest = folder.join(name);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::write(dest, code)?;
        tags.push_str(&format!("<script src=\"./{name}\" data-nova=\"{name}\"></script>\n"));
    }
    fs::write(folder.join("index.html"), format!("{}{}{}", page.head, tags, page.tail))?;
    fs::write(folder.join("screen.css"), include_str!("../native/browser/script_screen.css"))?;
    fs::write(folder.join("webgl_player.js"), PLAYER)?;
    for (name, src) in &mut page.files {
        let dest = folder.join(name);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::copy(&*src, &dest)?;
        // The optional release preview must match the bytes in the package.
        *src = dest;
    }
    if let Some(bank) = &mut page.audio_bank {
        bank.copy_to(&folder)?;
        let shipped = crate::audio::Bank::discover(&Library::at(folder.clone()))?;
        ensure!(shipped.files == bank.files, "Packaged audio changed");
        *bank = shipped;
    }
    let assets = &page.assets;
    let scripts = &page.scripts;
    // Audio stems such as "__proto__" must become own properties, just like
    // the computed keys used by the embedded preview.
    let data = serde_json::to_string(&serde_json::to_string(assets)?)?
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let mut assets_js = format!("window.OP_SCRIPT_ASSETS = JSON.parse({data});\n");
    if !scripts.is_empty() {
        assets_js.push_str(web::SCRIPT_ERRORS);
    }
    fs::write(folder.join("project_assets.js"), assets_js)?;

    fs::write(folder.join("game.js"), page.game(false)?)?;

    let zip = dir.join("Web.zip");
    crate::platform::zip_tree(&folder, &zip)?;
    let bytes = zip.metadata()?.len();
    let mut info = json!({
        "path": zip,
        "folder": folder,
        "name": title,
        "target": "web",
        "bundle": bundle,
        "script": true,
        "assets": page.files.len()+page.audio_bank.as_ref().map_or(0,|bank|bank.files.len()),
        "dimension": page.dimension,
        "signing": "none",
        "bytes": bytes
    });
    if page.preview {
        let path = dir.join("Preview.html");
        page.write_preview(&mut fs::File::create_new(&path)?)?;
        info["preview"] = json!(path);
        if let Some(json) = page.content.as_deref()
            && let Some(html) = web::editor_html(json)?
        {
            let editor = dir.join("StationMap.html");
            fs::write(&editor, html)?;
            info["mapEditor"] = json!(editor);
        }
    }
    fs::write(dir.join("build.json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(info)
}

#[cfg(test)]
mod script_web_tests {
    use super::*;
    use crate::{design, play::Game, program::Program};

    #[test]
    fn changing_audio_after_scan_refuses_release_and_keeps_previous_preview() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nova-audio-page-{}", crate::library::stamp()));
        crate::workfile::manage::create(&root, "station", None)?;
        let lib = Library::at(root.clone());
        let audio = root.join("audio");
        fs::create_dir_all(&audio)?;
        let source = audio.join("voice.wav");
        fs::write(&source, b"old")?;
        let design = design::Design::for_playback(&lib)?;
        let Some(Game::Script { program }) = &design.playable().unwrap().game else { unreachable!() };
        let page = script_page(&lib, "Test", program)?;
        let preview = root.join(".forge/Preview.html");
        fs::write(&preview, b"previous")?;
        fs::write(&source, b"changed length")?;
        assert!(crate::library::atomic_write(&preview, |out| page.write_preview(out)).is_err());
        assert_eq!(fs::read(&preview)?, b"previous");
        let dest = root.join("output");
        fs::create_dir(&dest)?;
        assert!(page.audio_bank.as_ref().unwrap().copy_to(&dest).is_err());
        assert!(!dest.join("audio/voice.wav").exists());
        fs::rename(&audio, root.join("other"))?;
        fs::create_dir(&audio)?;
        fs::write(&source, b"new")?;
        assert!(crate::library::atomic_write(&preview, |out| page.write_preview(out)).is_err());
        assert_eq!(fs::read(&preview)?, b"previous");
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    #[test]
    fn script_web_export_produces_offline_bilibili_toy_zip() -> Result<()> {
        let root = std::env::temp_dir().join(format!("op-nova-script-web-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let lib = Library::open(&root, true)?;
        let idea = "3D stylized tank diorama test";
        fs::write(root.join(design::BRIEF), idea)?;
        let plan = design::Plan {
            title: "Starfall 3D".into(),
            pitch: "3D miniature tank battle".into(),
            tasks: vec![design::Task {
                role: "hero".into(),
                kind: "model".into(),
                name: "Scout Tank".into(),
                brief: "Low-poly miniature scout tank".into(),
            }],
            game: Some(Game::Script {
                program: Program {
                    portrait: false,
                    goal: "Destroy enemy tanks".into(),
                    controls: "WASD move, Space fire".into(),
                    systems: vec!["3D combat".into()],
                    code: r##"
function frame(dt, i, g) {
  g.camera(0, 14, 16, 0, 0, 0, 48);
  g.light(-0.4, 0.9, 0.4, 0.48, "#162033", 80);
  g.box(0, -0.2, 0, 24, 0.4, 16, "#4d7c4f");
  g.cylinder(0, 0.6, 0, 0.8, 0.8, "#f0c432", 0, 0, 0);
  g.cone(4, 1.0, -3, 1.0, 2.0, "#2f6b3c", 0, 0, 0);
  g.ring3d(-4, 0.08, 2, 1.8, 0.08, "#00c6ff", 0, 0, 0);
  g.text("READY", 24, 28, 20, "#ffffff", "left");
}
"##
                    .into(),
                },
            }),
        };
        design::publish(&lib, idea, &plan)?;
        let res = crate::package::build(&lib, "web", Some("Starfall 3D"))?;
        assert_eq!(res["script"], true);
        assert_eq!(res["dimension"], "3D");
        let zip_path = PathBuf::from(res["path"].as_str().unwrap());
        assert!(zip_path.is_file());
        let folder = PathBuf::from(res["folder"].as_str().unwrap());
        let html = fs::read_to_string(folder.join("index.html"))?;
        assert!(html.contains("./webgl_player.js") && html.contains("./game.js"));
        assert!(!html.contains("./web/"));
        assert!(!fs::read_to_string(folder.join("game.js"))?.contains("\"web\":"));
        assert!(!html.contains("http://") && !html.contains("https://"));
        assert!(folder.join("webgl_player.js").is_file());
        assert!(folder.join("game.js").is_file());
        assert!(folder.join("project_assets.js").is_file());
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn web_project_keeps_ordered_scripts_separate_from_quickjs() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nova-web-{}", crate::library::stamp()));
        let lib = Library::open(&root, false)?;
        let program = Program {
            portrait: true,
            goal: "Defend camp".into(),
            controls: "Tap".into(),
            systems: vec!["Waves".into()],
            code: "function frame(dt, i, g) { if (g.isWeb) fight(); else g.rect(0,0,1,1,'#aaa'); }".into(),
        };
        for dir in ["web/game", "audio", "textures", "models"] {
            fs::create_dir_all(root.join(dir))?;
        }
        let large = format!("//{}\nfunction fight(){{}}", "x".repeat(604 * 1024));
        fs::write(root.join("web/sim.a1.js"), &large)?;
        fs::write(root.join("web/game/ui.js"), "fight();")?;
        fs::write(root.join("web/unused.js"), "unused")?;
        for file in [
            "audio/bgm.m4a",
            "textures/camp.png",
            "models/wall.glb",
            "audio/._bgm.m4a",
            "textures/._camp.png",
            "models/._wall.glb",
        ] {
            fs::write(root.join(file), b"stub")?;
        }
        let mut cfg = json!({
            "layout":"responsive", "platform":"toy", "lazyAssets":true, "preview":true,
            "scripts":["sim.a1.js", "game/ui.js"], "preload":{"images":["camp"],"models":["wall"]}
        });
        fs::write(root.join("web.json"), cfg.to_string())?;
        let dir = root.join("build");
        let result = build_script_web(&lib, &dir, "Camp", "test", &program)?;
        let folder = dir.join("Web");
        let html = fs::read_to_string(folder.join("index.html"))?;
        let mut tags = html.split("<script ");
        for src in
            ["./project_assets.js", "./webgl_player.js", "./web/sim.a1.js", "./web/game/ui.js", "./game.js"]
        {
            assert!(
                tags.by_ref().any(|tag| tag.starts_with(&format!("src=\"{src}\""))),
                "Missing or out of order: {src}"
            );
        }
        assert_eq!(fs::read_to_string(folder.join("web/sim.a1.js"))?, large);
        let boot = fs::read_to_string(folder.join("game.js"))?;
        assert!(boot.contains(r#""layout":"responsive""#) && boot.contains(r#""platform":"toy""#));
        assert!(boot.contains(r#""lazyAssets":true"#) && boot.contains(r#""images":["camp"]"#));
        assert!(!boot.contains("sim.a1.js") && boot.len() < 4096);
        assert_eq!(result["assets"], 3);
        let mut zip = zip::ZipArchive::new(fs::File::open(dir.join("Web.zip"))?)?;
        assert!(zip.by_name("web/game/ui.js").is_ok());
        assert!(zip.by_name("web/unused.js").is_err());
        assert!(zip.by_name("audio/bgm.m4a").is_ok());
        assert!(zip.by_name("Preview.html").is_err());
        let preview = fs::read_to_string(result["preview"].as_str().unwrap())?;
        assert!(preview.contains("data:audio/mp4;base64,") && !preview.contains("src=\"./"));
        drop(zip);
        let collision = root.join("textures/camp.webp");
        fs::write(&collision, b"stub")?;
        let err = build_script_web(&lib, &root.join("collision"), "Camp", "test", &program).unwrap_err();
        assert!(err.to_string().contains("camp.png") && err.to_string().contains("camp.webp"));
        fs::remove_file(collision)?;
        cfg["preload"]["images"] = json!(["missing"]);
        fs::write(root.join("web.json"), cfg.to_string())?;
        let err = build_script_web(&lib, &root.join("bad"), "Camp", "test", &program).unwrap_err();
        assert!(err.to_string().contains("missing"));
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
