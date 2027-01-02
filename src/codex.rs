//! Keep login and execution on the same CLI. Import only the selected model,
//! never user-defined providers, hooks or permissions from the CLI config.
use crate::{library::home, tools};
use anyhow::Result;
use std::{
    fmt, fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(target_os = "macos")]
pub fn desktop_cli() -> Option<PathBuf> {
    [
        "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
        "/Applications/Codex.app/Contents/Resources/codex",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|path| tools::executable(path))
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".codex"))
}

pub fn preferred_model() -> Option<String> {
    let path = config_dir().join("config.toml");
    let info = path.symlink_metadata().ok()?;
    if !info.is_file() || info.len() > 1024 * 1024 {
        return None;
    }
    let config = fs::read_to_string(path).ok()?.parse::<toml_edit::Document<String>>().ok()?;
    let id = config.get("model")?.as_str()?;
    if id.is_empty()
        || id.starts_with('-')
        || id.len() > 256
        || !id.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return None;
    }
    tools::models("Codex", 0).into_iter().find(|v| v == id)
}

pub fn command(model: &str, image: bool) -> Command {
    let mut cmd = Command::new(tools::find_bin("codex"));
    cmd.args([
        "exec",
        "--ignore-user-config",
        "--skip-git-repo-check",
        "--ephemeral",
        "--color",
        "never",
        "--sandbox",
        if image { "workspace-write" } else { "read-only" },
    ]);
    if !model.is_empty() {
        cmd.args(["--model", model]);
    }
    cmd
}

#[derive(Debug)]
pub struct Failure(pub &'static str);
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(crate::i18n::status(self.0))
    }
}
impl std::error::Error for Failure {}

// Inspect a bounded tail locally. Logs can contain the entire prompt and
// account metadata, so only expose predefined messages to the UI and history.
fn reason(provider: &str, folder: &Path) -> Option<Failure> {
    let mut file = fs::File::open(folder.join("run.log")).ok()?;
    let offset = file.metadata().ok()?.len().saturating_sub(8192);
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut tail = Vec::new();
    file.take(8192).read_to_end(&mut tail).ok()?;
    let log = String::from_utf8_lossy(&tail);
    let text = log.lines().rev().map(str::trim).find(|line| !line.is_empty())?;
    match provider {
        "Codex" | crate::blender::NAME => {
            let error: serde_json::Value =
                serde_json::from_str(text.strip_prefix("ERROR:")?.trim()).ok()?;
            (error["error"]["code"] == "model_not_found" || error["code"] == "model_not_found")
                .then_some(Failure("账号不支持此模型，请更换模型"))
        }
        "Antigravity" if text.contains("permission") && text.contains("auto-denied") => {
            Some(Failure("后台命令权限被拒绝"))
        }
        _ => None,
    }
}

pub fn diagnose(provider: &str, folder: &Path, output: Result<String>) -> Result<String> {
    if output.as_ref().is_ok_and(|s| !s.trim().is_empty()) {
        return output;
    }
    if let Err(e) = &output
        && (e.downcast_ref::<std::io::Error>().is_some()
            || e.downcast_ref::<std::sync::mpsc::RecvTimeoutError>().is_some())
    {
        return output;
    }
    if let Some(problem) = reason(provider, folder) {
        return Err(problem.into());
    }
    output
}
