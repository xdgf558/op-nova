//! Local, immutable checkpoints for the editable part of a workbench project.
//! History is intentionally outside both the catalog and the export file set.
use super::*;
use crate::i18n::tr;
pub mod proposals;
mod restore;
pub use restore::Recovery;
#[cfg(test)]
pub(crate) use restore::interrupt_restore;
mod store;
pub(crate) use store::plain;
#[cfg(test)]
mod tests;

type Files = BTreeMap<String, String>;
const PENDING: &str = "restore.json";
const FORMAT_VERSION: u8 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Cause {
    Manual,
    BeforeRestore,
    BeforeProposal,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    schema: u8,
    project_id: String,
    stamp: String,
    cause: Cause,
    note: String,
    files: Files,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    pub created_at: u64,
    pub cause: Cause,
    pub note: String,
    pub file_count: usize,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub snapshots: Vec<Snapshot>,
    pub unreadable: usize,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<Excerpt>,
}
#[derive(Debug, Serialize)]
pub struct Excerpt {
    pub line: usize,
    pub current: String,
    pub target: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub snapshot: String,
    pub current_revision: String,
    pub changes: Vec<Change>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub snapshot: String,
    pub safety_snapshot: Option<String>,
    pub changed: usize,
}

fn history_dir(lib: &Library) -> PathBuf {
    lib.0.join(".forge/history")
}
pub(crate) fn ensure_ready(lib: &Library) -> Result<()> {
    let base = history_dir(lib);
    if !present(&base)? {
        return Ok(());
    }
    ensure!(base.symlink_metadata()?.is_dir(), "Invalid history directory");
    ensure!(
        !present(&base.join(PENDING))?,
        tr(
            r#"上次恢复未完成。关闭其他编辑器，运行 project '{"op":"recover"}' 回退。"#,
            r#"Interrupted restore. Close other editors and run project '{"op":"recover"}' to roll back."#
        )
    );
    Ok(())
}

struct History {
    lib: Library,
    project: String,
    directory: String,
    base: PathBuf,
}
impl History {
    fn open(lib: &Library) -> Result<Self> {
        lib.verify_opened()?;
        check_root(lib)?;
        let meta = manifest(lib)?.context(tr("请先升级旧项目", "Upgrade this project first"))?;
        let directory = directory_id(&lib.0)?;
        let mut pinned = lib.clone();
        pinned.bind(&directory, &meta.project_id)?;
        Ok(Self { lib: pinned, project: meta.project_id, directory, base: history_dir(lib) })
    }
    fn current(&self) -> Result<Files> {
        self.anchor()?;
        let files = transfer::project_sources(&self.lib, false)?
            .into_iter()
            .map(|(path, hash)| {
                Ok((path.to_str().context("Invalid source name")?.replace('\\', "/"), hash))
            })
            .collect::<Result<Files>>()?;
        self.anchor()?;
        Ok(files)
    }
    fn revision(&self, files: &Files) -> Result<String> {
        Ok(digest(&serde_json::to_vec(&(&self.directory, &self.project, files))?))
    }
    fn anchor(&self) -> Result<()> {
        ensure!(
            canonical(&self.lib.0)? == self.lib.0 && directory_id(&self.lib.0)? == self.directory,
            tr("工程目录已更换，请重新打开", "Project folder replaced. Reopen the project.")
        );
        check_directories(&self.lib)?;
        if present(&self.base)? {
            ensure!(self.base.symlink_metadata()?.is_dir(), "Invalid history directory");
        }
        Ok(())
    }
}
fn changes(before: &Files, after: &Files) -> Vec<Change> {
    before
        .keys()
        .chain(after.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|p| before.get(*p) != after.get(*p))
        .map(|p| Change {
            path: p.clone(),
            before: before.get(p).cloned(),
            after: after.get(p).cloned(),
            excerpt: None,
        })
        .collect()
}

pub fn list(lib: &Library) -> Result<Timeline> {
    let store = History::open(lib)?;
    let result = store.list()?;
    store.lib.verify_opened()?;
    Ok(result)
}
pub fn snapshot(lib: &Library, note: &str) -> Result<Snapshot> {
    let store = History::open(lib)?;
    let _lock = store.lib.lock()?;
    let files = store.current()?;
    design::Design::load(&store.lib)?.active.context("Missing workbench content")?;
    store.save(files, Cause::Manual, note.trim())
}
pub fn retained(lib: &Library) -> Result<PathBuf> {
    let history = History::open(lib)?;
    let path = history.base.join("retained");
    ensure!(present(&path)?, tr("还没有暂存原件", "No retained files yet"));
    store::directory(&path, false)?;
    history.lib.verify_opened()?;
    Ok(path)
}
pub fn diff(lib: &Library, id: &str) -> Result<Comparison> {
    let store = History::open(lib)?;
    let target = store.record(id)?;
    let files = store.current()?;
    let mut changes = changes(&files, &target.files);
    let mut budget = 8 * 1024 * 1024;
    for change in &mut changes {
        change.excerpt = store.excerpt(change, &mut budget)?;
    }
    store.lib.verify_opened()?;
    Ok(Comparison { snapshot: id.into(), current_revision: store.revision(&files)?, changes })
}
pub fn restore(lib: &Library, id: &str, expected: &str) -> Result<Restored> {
    let store = History::open(lib)?;
    let _lock = store.lib.lock()?;
    let target = store.record(id)?;
    let files = store.current()?;
    ensure!(
        store.revision(&files)? == expected,
        tr("工程已变化，请重新比较", "Project changed. Compare again.")
    );
    store.apply(files, id, &target, None)
}
pub(super) fn command(lib: &Library, args: &Value) -> Result<Value> {
    for field in ["note", "snapshot", "expectedRevision"] {
        ensure!(args.get(field).is_none_or(Value::is_string), "Expected string for {field}");
    }
    if args["op"] == "recover" {
        let ticket = Recovery::load(lib)?.context("No interrupted restore")?;
        ensure!(args["projectId"].as_str().is_none_or(|id| id == ticket.id()), "Project changed");
        return ticket.rollback();
    }
    let mut lib = lib.clone();
    if let Some(id) = args["projectId"].as_str() {
        lib.bind(&directory_id(&lib.0)?, id)?;
    }
    let id = || args["snapshot"].as_str().context("Missing snapshot");
    match args["op"].as_str() {
        Some("history") => Ok(serde_json::to_value(list(&lib)?)?),
        Some("snapshot") => Ok(serde_json::to_value(snapshot(&lib, args["note"].as_str().unwrap_or(""))?)?),
        Some("diff") => Ok(serde_json::to_value(diff(&lib, id()?)?)?),
        Some("restore") => Ok(serde_json::to_value(restore(
            &lib,
            id()?,
            args["expectedRevision"].as_str().context("Compare the snapshot first")?,
        )?)?),
        _ => bail!("Unknown history operation"),
    }
}
