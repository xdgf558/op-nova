//! Metadata only. Opening an external project must never bootstrap a library,
//! execute build tools or reveal its source to a model.
use crate::{i18n::tr, workfile};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const FILE_LIMIT: u64 = 256 * 1024;
const MAX_ITEMS: usize = 20_000;

fn plain(path: &Path, dir: bool) -> bool {
    path.symlink_metadata().is_ok_and(|m| if dir { m.is_dir() } else { m.is_file() })
}

pub fn external(root: &Path) -> bool {
    if !root.is_dir()
        || root.join("nova.json").symlink_metadata().is_ok()
        || root.join("plan.json").symlink_metadata().is_ok()
        || root.join("survival.json").symlink_metadata().is_ok()
        || root.join(crate::battle::DRAFT).symlink_metadata().is_ok()
        || root.join(crate::battle::LIVE).symlink_metadata().is_ok()
    {
        return false;
    }
    // Old workspaces can contain src/ and assets/ alongside a draft.
    // A recognized project file or executable entry outranks those weak hints.
    let strong = [
        "project.godot",
        "game.js",
        "main.lua",
        "index.html",
        "package.json",
        "project.config.json",
        "project.json",
        "Game.project",
        "deno.json",
        "play/index.html",
        "play/game.js",
        "nova/nova.json",
    ]
    .iter()
    .any(|f| plain(&root.join(f), false))
        || (plain(&root.join("Assets"), true) && plain(&root.join("ProjectSettings"), true))
        || root.read_dir().is_ok_and(|mut it| {
            it.by_ref().take(256).flatten().any(|e| {
                e.file_type().is_ok_and(|t| t.is_file())
                    && e.path()
                        .extension()
                        .is_some_and(|ext| ext == "uproject" || ext == "html" || ext == "love")
            })
        });
    if strong {
        return true;
    }
    if root.join(".forge").exists()
        || root.join("game.md").exists()
        || root.join("dimension.txt").exists()
        || root.join("web.json").exists()
    {
        return false;
    }
    plain(&root.join("game.json"), false)
        || ["nova", "play", "Assets", "ProjectSettings", "src", "Source"]
            .iter()
            .any(|d| plain(&root.join(d), true))
}

// Project metadata is managed by the editor. Standard external game.json
// files (e.g. mini game settings) are not Station Cat manifests.
pub(super) fn managed(key: &str, native: bool) -> bool {
    let lower = key.to_ascii_lowercase();
    matches!(lower.as_str(), "battle.json" | "battle.draft.json" | "survival.json")
        || (native && matches!(lower.as_str(), "web.json" | "game.json"))
}

pub fn ignored(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name.to_ascii_lowercase().as_str(),
            "node_modules"
                | "vendor"
                | "library"
                | "obj"
                | "target"
                | "deriveddata"
                | "build"
                | "builds"
                | "dist"
                | "out"
                | "exports"
                | "logs"
                | "temp"
                | "tmp"
                | "__pycache__"
                | "cache"
                | "pods"
                | "bin"
                | "intermediate"
                | "saved"
                | "coverage"
                | "packages.lock.json"
                | "package-lock.json"
                | "pnpm-lock.yaml"
                | "yarn.lock"
        )
}
pub fn allowed(path: &str) -> bool {
    if path.is_empty()
        || path
            .chars()
            .any(|c| matches!(c, '\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        || path.len() > 512
        || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
    {
        return false;
    }
    if path.split('/').any(|c| c.is_empty() || ignored(c) || c.ends_with([' ', '.'])) {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    if [
        "secret",
        "password",
        "credential",
        "access_token",
        "apikey",
        "api_key",
        "privatekey",
        "private_key",
        "service-account",
        "service_account",
        "id_rsa",
        "oauth",
        "auth.json",
        "keychain",
        "keystore",
        "signing",
        "google-services.json",
        "local.settings.json",
        "authkey",
        "token.json",
        "config.local",
    ]
    .iter()
    .any(|word| lower.contains(word))
    {
        return false;
    }
    let leaf = lower.rsplit('/').next().unwrap();
    if matches!(
        leaf,
        "nova.json"
            | "plan.json"
            | "game.md"
            | "package.json"
            | "tsconfig.json"
            | "settings.json"
            | "project.private.config.json"
            | "agents.md"
            | "claude.md"
            | "gemini.md"
    ) || leaf.ends_with(".min.js")
        || leaf.ends_with(".map")
    {
        return false;
    }
    matches!(
        leaf.rsplit_once('.').map(|(_, ext)| ext),
        Some(
            "js" | "mjs"
                | "cjs"
                | "jsx"
                | "ts"
                | "tsx"
                | "css"
                | "html"
                | "vue"
                | "gd"
                | "cs"
                | "lua"
                | "rs"
                | "cpp"
                | "cc"
                | "h"
                | "hpp"
                | "c"
                | "py"
                | "swift"
                | "java"
                | "kt"
                | "json"
                | "csv"
                | "md"
                | "glsl"
                | "wgsl"
                | "shader"
                | "tscn"
        )
    )
}

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub path: String,
    pub bytes: u64,
    pub modified: u64,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub kind: String,
    pub entries: Vec<String>,
    pub recent: Vec<Item>,
    pub files: usize,
    pub code: usize,
    pub data: usize,
    pub art: usize,
    pub sound: usize,
    pub tests: usize,
    pub partial: bool,
    #[serde(skip)]
    pub sources: Vec<Item>,
    #[serde(skip)]
    pub nested: Option<(PathBuf, String)>,
    #[serde(skip)]
    pub seen: usize,
}
impl Report {
    pub fn inspect(root: &Path) -> Result<Self> {
        let id = workfile::directory_id(root)?;
        let mut report = Self::default();
        report.walk(root, root, 0, false, workfile::present(&root.join("nova.json"))?)?;
        ensure!(workfile::directory_id(root)? == id, "Project changed");
        let has = |name: &str| plain(&root.join(name), false);
        report.kind = if has("nova.json") {
            "Station Cat"
        } else if has("project.godot") {
            "Godot"
        } else if plain(&root.join("Assets"), true) && plain(&root.join("ProjectSettings"), true) {
            "Unity"
        } else if report.entries.iter().any(|v| v.ends_with(".uproject")) {
            "Unreal Engine"
        } else if has("game.json") && has("game.js") {
            "Mini Game"
        } else if has("package.json") || report.entries.iter().any(|v| v.ends_with(".html")) {
            "Web / JavaScript"
        } else {
            "Game"
        }
        .into();
        report.entries.sort_by_key(|path| {
            (
                if path.ends_with("nova.json") {
                    0
                } else if path.ends_with("index.html") {
                    1
                } else if path.ends_with("game.js") {
                    2
                } else {
                    3
                },
                path.len(),
                path.clone(),
            )
        });
        report.entries.truncate(24);
        for entry in &report.entries {
            if entry.ends_with("/nova.json") {
                let path = root.join(entry).parent().unwrap().to_path_buf();
                report.nested = Some((path.clone(), workfile::directory_id(&path)?));
                break;
            }
        }
        report.sources.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
        report.recent = report.sources.iter().take(6).cloned().collect();
        report.sources.sort_by_key(|x| (!report.entries.contains(&x.path), x.path.clone()));
        ensure!(workfile::directory_id(root)? == id, "Project changed");
        Ok(report)
    }

    fn walk(&mut self, root: &Path, dir: &Path, depth: usize, nested: bool, native: bool) -> Result<()> {
        if depth > 12 || self.seen >= MAX_ITEMS {
            self.partial = true;
            return Ok(());
        }
        if !plain(dir, true) || workfile::canonical(dir)? != dir {
            self.partial = true;
            return Ok(());
        }
        let nested = nested || (depth > 0 && workfile::present(&dir.join("nova.json"))?);
        for file in fs::read_dir(dir)? {
            if self.seen >= MAX_ITEMS {
                self.partial = true;
                break;
            }
            self.seen += 1;
            let Ok(file) = file else {
                self.partial = true;
                continue;
            };
            let path = file.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else { continue };
            if ignored(name) || name.contains(['\\', ':']) || name.chars().any(char::is_control) {
                continue;
            }
            let Ok(meta) = path.symlink_metadata() else {
                self.partial = true;
                continue;
            };
            if meta.is_dir() {
                if self.walk(root, &path, depth + 1, nested, native).is_err() {
                    self.partial = true
                }
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let file = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            self.files += 1;
            let lower = name.to_ascii_lowercase();
            let ext = lower.rsplit_once('.').map_or("", |(_, ext)| ext);
            if depth <= 3
                && (matches!(
                    lower.as_str(),
                    "nova.json"
                        | "play.html"
                        | "index.html"
                        | "game.js"
                        | "main.js"
                        | "main.ts"
                        | "main.lua"
                        | "main.gd"
                        | "project.godot"
                        | "project.config.json"
                        | "web.json"
                ) || ext == "uproject"
                    || (ext == "html" && depth == 0))
            {
                self.entries.push(file.clone());
            }
            if lower.contains(".test.")
                || lower.contains(".spec.")
                || lower.starts_with("test_")
                || file.split('/').any(|s| s == "tests" || s == "test")
            {
                self.tests += 1
            }
            match ext {
                "wav" | "mp3" | "ogg" | "m4a" | "flac" => self.sound += 1,
                "png" | "jpg" | "jpeg" | "webp" | "svg" | "glb" | "gltf" | "blend" | "fbx" => self.art += 1,
                "json" | "csv" | "tsv" | "yaml" | "yml" | "tscn" => self.data += 1,
                "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "rs" | "gd" | "cs" | "cpp" | "cc"
                | "swift" | "py" | "lua" | "java" | "kt" | "c" => self.code += 1,
                _ => (),
            }
            if !nested
                && !managed(&file, native)
                && allowed(&file)
                && meta.len() > 0
                && meta.len() <= FILE_LIMIT
            {
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |v| v.as_secs());
                self.sources.push(Item { path: file, bytes: meta.len(), modified });
            }
        }
        Ok(())
    }

    pub fn summary(&self) -> Vec<String> {
        let mut rows = vec![
            tr_format!("识别到 {} · {} 个文件", "{} · {} files", self.kind, self.files),
            tr_format!(
                "源码 {}   数据 {}   美术 {}   音频 {}",
                "Code {}   Data {}   Art {}   Audio {}",
                self.code,
                self.data,
                self.art,
                self.sound
            ),
            tr_format!("测试线索 {} 个文件 · 尚未运行", "{} potential test files · not run", self.tests),
        ];
        if self.partial {
            rows.push(tr("部分目录未读取或已达扫描上限", "Partial scan or scan limit reached").into())
        }
        rows.extend(self.entries.iter().map(|v| tr_format!("入口线索   {v}", "Entry   {v}")));
        if self.entries.is_empty() {
            rows.push(tr("未找到明确的启动入口", "No known entry point found").into())
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        for item in &self.recent {
            let age = now.saturating_sub(item.modified) / 86400;
            let name = &item.path;
            let when = if item.modified == 0 {
                tr("时间未知", "Unknown date").to_string()
            } else if age == 0 {
                tr("24 小时内", "Last 24h").into()
            } else {
                tr_format!("{age} 天前", "{age}d ago")
            };
            rows.push(format!("{when}   {name}"));
        }
        rows
    }
}
