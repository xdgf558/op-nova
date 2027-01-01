mod station;
pub(super) use station::editor_html;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::HashSet, fs, io::ErrorKind, path::Path};

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Layout {
    #[default]
    Fixed,
    Responsive,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Platform {
    #[default]
    None,
    Toy,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Preload {
    images: Vec<String>,
    models: Vec<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Manifest {
    layout: Layout,
    platform: Platform,
    lazy_assets: bool,
    preload: Preload,
    #[serde(skip_serializing)]
    scripts: Vec<String>,
    #[serde(skip_serializing)]
    content: Vec<String>,
    #[serde(skip_serializing)]
    pub(super) preview: bool,
}

impl Manifest {
    pub(super) fn load(root: &Path) -> Result<Option<Self>> {
        let file = root.join("web.json");
        let meta = match file.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            result => result.context("无法检查 web.json")?,
        };
        ensure!(meta.is_file() && meta.len() <= 64 * 1024, "web.json 必须是 64 KiB 以内的普通文件");
        let contents = fs::read_to_string(file).context("无法读取 web.json")?;
        let data: Value = serde_json::from_str(&contents).map_err(|e| anyhow::anyhow!("web.json: {e}"))?;
        ensure!(data.is_object(), "web.json 应为 JSON 对象");
        ensure!(data.get("preload").is_none_or(Value::is_object), "web.json preload 必须是对象");
        let config: Self = serde_json::from_value(data).map_err(|e| anyhow::anyhow!("web.json: {e}"))?;
        ensure!(config.scripts.len() <= 128, "web.json 最多允许 128 个脚本");
        Ok(Some(config))
    }

    pub(super) fn check_preload(
        &self,
        images: &Map<String, Value>,
        models: &Map<String, Value>,
    ) -> Result<()> {
        for (kind, keys, assets) in
            [("images", &self.preload.images, images), ("models", &self.preload.models, models)]
        {
            for key in keys {
                ensure!(assets.contains_key(key), "web.json preload.{kind} 找不到资源 {key}");
            }
        }
        Ok(())
    }

    pub(super) fn has_content(&self) -> bool {
        !self.content.is_empty()
    }
    pub(super) fn declared_sources(&self) -> impl Iterator<Item = String> + '_ {
        self.scripts
            .iter()
            .map(|p| format!("web/{p}"))
            .chain(self.content.iter().map(|p| format!("content/{p}")))
    }
}

impl super::ScriptPage {
    pub(super) fn write_preview(&self, dest: &mut fs::File) -> Result<()> {
        let head = &self.head;
        let assets = &self.assets;
        use base64::{engine::general_purpose::STANDARD, write::EncoderWriter};
        use std::io::{self, Write};

        fn encode(mut input: impl io::Read, out: &mut impl Write) -> io::Result<()> {
            let mut encoder = EncoderWriter::new(out, &STANDARD);
            io::copy(&mut input, &mut encoder)?;
            encoder.finish()?;
            Ok(())
        }
        let mut out = io::BufWriter::new(dest);
        let (body, _) = head.split_once(r#"<script src="./project_assets.js">"#).context("Web template")?;
        let css = include_str!("../../native/browser/script_screen.css");
        write!(
            out,
            "{}<script>window.OP_SCRIPT_ASSETS={{",
            body.replace(
                r#"<link rel="stylesheet" href="./screen.css">"#,
                &format!("<style>{css}</style>")
            )
        )?;
        for (i, kind) in ["images", "models", "audio"].iter().enumerate() {
            if i != 0 {
                write!(out, ",")?;
            }
            write!(out, "{kind}:{{")?;
            for (j, (role, url)) in assets[*kind].as_object().context("Web asset map")?.iter().enumerate() {
                if j != 0 {
                    write!(out, ",")?;
                }
                let file = url.as_str().and_then(|s| s.strip_prefix("./")).context("Web asset URL")?;
                let ext = file.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
                let mime = match ext.as_str() {
                    "jpg" | "jpeg" => "image/jpeg",
                    "webp" => "image/webp",
                    "png" => "image/png",
                    "glb" => "model/gltf-binary",
                    "m4a" => "audio/mp4",
                    "mp3" => "audio/mpeg",
                    "ogg" => "audio/ogg",
                    "wav" => "audio/wav",
                    _ => anyhow::bail!("无法预览 {file}"),
                };
                let key = serde_json::to_string(role)?.replace('<', "\\u003c");
                write!(out, r#"[{key}]:"data:{mime};base64,"#)?;
                if *kind == "audio"
                    && let Some(bank) = &self.audio_bank
                {
                    encode(bank.read(role)?.as_slice(), &mut out)?;
                } else {
                    encode(fs::File::open(self.files.get(file).context("Web asset source")?)?, &mut out)?;
                }
                write!(out, "\"")?;
            }
            write!(out, "}}")?;
        }
        let errors = if self.scripts.is_empty() { "" } else { SCRIPT_ERRORS };
        writeln!(out, "}};{errors}</script>")?;
        let game = self.game(true)?;
        let scripts = std::iter::once(("", super::PLAYER))
            .chain(self.scripts.iter().map(|(name, code)| (name.as_str(), code.as_str())))
            .chain(std::iter::once(("", game.as_str())));
        for (name, script) in scripts {
            write!(out, r#"<script src="data:text/javascript;charset=utf-8;base64,"#)?;
            encode(script.as_bytes(), &mut out)?;
            writeln!(out, r#"" data-nova="{name}"></script>"#)?;
        }
        writeln!(out, "</body></html>")?;
        out.flush()?;
        Ok(())
    }
}
impl Manifest {
    pub(super) fn load_scripts(&self, root: &Path) -> Result<Vec<(String, String)>> {
        let mut scripts = Vec::new();
        if self.has_content() {
            scripts.push(("station.js".into(), station::SDK.to_owned()));
        }
        let mut seen = HashSet::new();
        let mut remaining = 8 * 1024 * 1024;
        for path in &self.scripts {
            ensure!(valid_path(path, ".js"), "web.json 中的脚本路径无效: {path}");
            ensure!(seen.insert(path.to_ascii_lowercase()), "web.json 脚本重复: {path}");
            let mut src = root.join("web");
            for part in path.split('/') {
                ensure!(!src.is_symlink() && src.is_dir(), "脚本目录缺失或为符号链接: web/{path}");
                src.push(part);
            }
            let meta = src.symlink_metadata().with_context(|| format!("找不到 web/{path}"))?;
            ensure!(meta.is_file(), "必须是普通文件: web/{path}");
            ensure!(meta.len() <= remaining, "web.json 附加脚本总大小超过 8 MiB: {path}");
            remaining -= meta.len();
            let code =
                fs::read_to_string(&src).with_context(|| format!("无法读取 UTF-8 脚本 web/{path}"))?;
            scripts.push((format!("web/{path}"), code));
        }
        Ok(scripts)
    }
}

fn valid_path(path: &str, suffix: &str) -> bool {
    path.len() <= 240
        && path.ends_with(suffix)
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        })
}

pub(super) const SCRIPT_ERRORS: &str = r#"
(function () {
  function failed(event) {
    const script = event.target instanceof HTMLScriptElement ? event.target : document.currentScript;
    const name = script?.dataset.nova || (event.filename &&
      Array.from(document.scripts).find(el => el.src === event.filename)?.dataset.nova);
    if (!name) return;
    const box = document.getElementById("err-box");
    if (!box.hidden) return;
    box.textContent = "无法加载或执行脚本 " + name;
    box.hidden = false;
  }
  window.addEventListener("error", failed, true);
  window.addEventListener("load", () => window.removeEventListener("error", failed, true), { once: true });
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_manifest_is_not_an_absent_manifest() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nova-manifest-{}", crate::library::stamp()));
        fs::create_dir_all(&root)?;
        assert!(Manifest::load(&root)?.is_none());
        let file = root.join("web.json");
        for invalid in [
            "[]",
            "{",
            r#"{"layout":"portrait"}"#,
            r#"{"platform":"other"}"#,
            r#"{"preload":[]}"#,
            r#"{"preload":{"image":["camp"]}}"#,
            r#"{"script":[]}"#,
        ] {
            fs::write(&file, invalid)?;
            assert!(Manifest::load(&root).is_err(), "{invalid}");
        }
        fs::write(&file, format!("{{}}{}", " ".repeat(64 * 1024)))?;
        assert!(Manifest::load(&root).is_err());
        fs::write(&file, serde_json::json!({"scripts":vec!["a.js";129]}).to_string())?;
        assert!(Manifest::load(&root).is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn scripts_stay_local_and_bounded() -> Result<()> {
        for path in [
            "../sim.js",
            "/sim.js",
            ".hidden/app.js",
            "a//b.js",
            "a/../b.js",
            "a\\b.js",
            "file:///abc.js",
            "sim.js?x",
            "sim.js#foo.js",
            "a%.js",
            "bad\".js",
            "a.js/foo.html",
            "http://other/sim.js",
        ] {
            assert!(!valid_path(path, ".js"), "{path}");
        }
        let root = std::env::temp_dir().join(format!("nova-scripts-{}", crate::library::stamp()));
        let dir = root.join("web");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("sim.js"), "let n = 1;")?;
        let export = |paths: &[&str]| {
            Manifest { scripts: paths.iter().map(|s| s.to_string()).collect(), ..Default::default() }
                .load_scripts(&root)
        };
        assert!(export(&["sim.js", "Sim.js"]).unwrap_err().to_string().contains("重复"));
        assert!(export(&["missing.js"]).is_err());
        fs::File::create(dir.join("huge.js"))?.set_len(8 * 1024 * 1024)?;
        assert!(export(&["sim.js", "huge.js"]).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(dir.join("sim.js"), dir.join("alias.js"))?;
            symlink(&dir, dir.join("sub"))?;
            assert!(export(&["alias.js"]).is_err());
            assert!(export(&["sub/sim.js"]).is_err());
            symlink(dir.join("sim.js"), root.join("web.json"))?;
            assert!(Manifest::load(&root).is_err());
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
