use super::{Manifest, valid_path};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{collections::HashSet, fs, path::Path};

pub(super) const SDK: &str = concat!(
    "(function (module) {\n\"use strict\";\n",
    include_str!("../../../native/browser/station/catalog.js"),
    include_str!("../../../native/browser/station/world.js"),
    include_str!("../../../native/browser/station/actor.js"),
    include_str!("../../../native/browser/station/saves.js"),
    include_str!("../../../native/browser/station/services.js"),
    include_str!("../../../native/browser/station/runtime.js"),
    "\n})();\n"
);

impl Manifest {
    pub(in crate::portable) fn check_edits(
        &self,
        root: &Path,
        edits: &std::collections::BTreeMap<String, Vec<u8>>,
    ) -> Result<()> {
        let (mut packs, _) = self.read_packs(root)?;
        for (path, next) in edits {
            let name = path.strip_prefix("content/").context("Expected a content pack")?;
            let i = self
                .content
                .iter()
                .position(|s| s == name)
                .with_context(|| format!("Not declared in web.json: {path}"))?;
            packs[i] = std::str::from_utf8(next)?.to_owned();
        }
        ensure!(packs.iter().map(String::len).sum::<usize>() <= 2 * 1024 * 1024, "Content exceeds 2 MiB");
        validate(&format!("[{}]", packs.join(",")))
    }

    // Check the same bounded files as export without running QuickJS on the UI thread.
    pub(in crate::portable) fn has_maps(&self, root: &Path) -> Result<bool> {
        Ok(self.read_packs(root)?.1)
    }

    fn read_packs(&self, root: &Path) -> Result<(Vec<String>, bool)> {
        let mut maps = false;
        ensure!(self.content.len() <= 64, "web.json 最多允许 64 个内容包");
        let mut seen = HashSet::new();
        let mut remaining = 2 * 1024 * 1024;
        let mut packs = Vec::new();
        for path in &self.content {
            ensure!(valid_path(path, ".json"), "web.json 内容包路径无效: {path}");
            ensure!(seen.insert(path.to_ascii_lowercase()), "web.json 内容包重复: {path}");
            let mut src = root.join("content");
            for part in path.split('/') {
                ensure!(!src.is_symlink() && src.is_dir(), "目录缺失或为符号链接: content/{path}");
                src.push(part);
            }
            let meta = src.symlink_metadata().with_context(|| format!("找不到 content/{path}"))?;
            ensure!(meta.is_file(), "必须是普通文件: content/{path}");
            ensure!(meta.len() <= remaining, "web.json 内容包总大小超过 2 MiB: {path}");
            remaining -= meta.len();
            let json = fs::read_to_string(src).with_context(|| format!("无法读取 content/{path}"))?;
            let pack: serde_json::Value =
                serde_json::from_str(&json).with_context(|| format!("无效的 JSON 文件 content/{path}"))?;
            maps |= contains_maps(&pack);
            packs.push(json);
        }
        Ok((packs, maps))
    }

    pub(in crate::portable) fn content_json(&self, root: &Path) -> Result<Option<String>> {
        let (packs, _) = self.read_packs(root)?;
        if packs.is_empty() {
            return Ok(None);
        }
        // Keep the JSON as data. Both validation and boot use JSON.parse, so
        // metadata like "__proto__" cannot become a JS object literal setter.
        let json = format!("[{}]", packs.join(","));
        validate(&json).with_context(|| format!("web.json content {:?}", self.content))?;
        Ok(Some(json))
    }
}

fn contains_maps(pack: &serde_json::Value) -> bool {
    pack["maps"].as_array().is_some_and(|v| !v.is_empty())
}

// Build the editor *outside* Web.zip from the same validated snapshot as the
// game, including any dependencies without maps. Substitute user data last.
pub(in crate::portable) fn editor_html(json: &str) -> Result<Option<String>> {
    let mut packs: Vec<serde_json::Value> = serde_json::from_str(json)?;
    let Some(i) = packs.iter().position(contains_maps) else {
        return Ok(None);
    };
    packs[..=i].rotate_right(1);
    let data = serde_json::to_string(&packs)?.replace('<', "\\u003c");
    Ok(Some(
        include_str!("../../../tools/station-map/index.html")
            .replace("@@mark@@", &STANDARD.encode(include_bytes!("../../../assets/nova-mark.png")))
            .replace("@@studio@@", &STANDARD.encode(include_bytes!("../../../assets/studio/beacon.jpg")))
            .replace("@@style@@", include_str!("../../../tools/station-map/editor.css"))
            .replace("@@catalog@@", include_str!("../../../native/browser/station/catalog.js"))
            .replace("@@editor@@", include_str!("../../../tools/station-map/editor.js"))
            .replace("@@sample@@", &data),
    ))
}

// Use the exact same reference and geometry checks as the editor and browser.
// Never execute scripts from the project to validate a content pack.
fn validate(json: &str) -> Result<()> {
    let rt = rquickjs::Runtime::new().map_err(|e| anyhow::anyhow!("{e}"))?;
    rt.set_memory_limit(64 * 1024 * 1024);
    rt.set_max_stack_size(1024 * 1024);
    let ctx = rquickjs::Context::full(&rt).map_err(|e| anyhow::anyhow!("{e}"))?;
    ctx.with(|q| {
        q.globals().set("packText", json).map_err(|e| anyhow::anyhow!("{e}"))?;
        let error = q.eval::<String, _>(concat!(
            include_str!("../../../native/browser/station/catalog.js"),
            "\n;(() => {try {makeCatalog(JSON.parse(packText)); return ''} catch(e) {return String(e)}})()"
        )).map_err(|e| anyhow::anyhow!("检查内容包失败: {e}"))?;
        ensure!(error.is_empty(), "{error}");
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_linked_packs_without_project_scripts() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/station-04");
        let mut config = Manifest { content: vec!["camp.json".into()], ..Default::default() };
        assert!(format!("{:#}", config.content_json(&root).unwrap_err()).contains("bunker4"));
        config.content.push("bunker.json".into());
        let packs = config.content_json(&root)?.unwrap();
        assert!(packs.contains("四号地堡"));
        assert!(serde_json::to_value(&config)?.get("content").is_none());
        Ok(())
    }

    #[test]
    fn editor_preserves_dependencies_and_cannot_terminate_its_data_tag() -> Result<()> {
        assert!(editor_html(r#"[{"id":"guns","schema":1}]"#)?.is_none());
        let html = editor_html(r#"[{"id":"guns"},{"id":"base","maps":[{"name":"</script>@@editor@@"}]}]"#)?
            .unwrap();
        let data = html.split_once(r#"id="sample" type="application/json">"#).unwrap().1;
        let packs: serde_json::Value = serde_json::from_str(data.split_once("</script>").unwrap().0)?;
        assert_eq!(packs[0]["maps"][0]["name"], "</script>@@editor@@");
        assert_eq!(packs[1]["id"], "guns");
        Ok(())
    }

    #[test]
    fn only_read_bounded_local_pack_files() -> Result<()> {
        let root = std::env::temp_dir().join(format!("nova-packs-{}", crate::library::stamp()));
        let dir = root.join("content");
        fs::create_dir_all(&dir)?;
        let load = |files: Vec<&str>| {
            Manifest { content: files.into_iter().map(str::to_owned).collect(), ..Default::default() }
                .content_json(&root)
        };
        assert!(load(vec![])?.is_none());
        let path = dir.join("a.json");
        fs::write(&path, r#"{"schema":1,"id":"x"}"#)?;
        for files in [
            vec!["/a.json"],
            vec!["a.json"; 65],
            vec!["a.json", "A.json"],
            vec![".a.json"],
            vec!["../a.json"],
            vec!["a//b.json"],
            vec!["a.js"],
            vec!["a.json?x"],
        ] {
            assert!(load(files).is_err());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&path, dir.join("alias.json"))?;
            std::os::unix::fs::symlink(&dir, dir.join("link"))?;
            assert!(load(vec!["alias.json"]).is_err());
            assert!(load(vec!["link/a.json"]).is_err());
        }
        fs::write(&path, "{")?;
        assert!(load(vec!["a.json"]).is_err());
        fs::write(&path, " ".repeat(2 * 1024 * 1024 + 1))?;
        assert!(load(vec!["a.json"]).is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
