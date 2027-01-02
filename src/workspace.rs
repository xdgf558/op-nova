//! Workspace navigation stays separate from the existing editor modes.
//! No filesystem traversal, parsing or digest work in the render loop.
use crate::{
    i18n::tr,
    library::Library,
    package,
    studio::Nova,
    workfile::{
        self,
        catalog::{self, Catalog, Kind, Module, Resource},
    },
};
use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};
use winit::keyboard::{Key, ModifiersState, NamedKey};
pub mod building;
pub mod inbox;
#[cfg(test)]
mod tests;
pub mod versions;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    Tools,
    #[default]
    Files,
    Details,
    Issues,
}

#[derive(Default)]
pub struct Workspace {
    pub builds: Option<building::Panel>,
    pub versions: Option<versions::Versions>,
    pub inbox: Option<inbox::Inbox>,
    pub index: Option<Catalog>,
    pending: Option<mpsc::Receiver<Result<Catalog>>>,
    pub tab: Tab,
    pub counts: std::collections::BTreeMap<Kind, usize>,
    preview: Option<(String, Result<crate::art::Media>)>,
    preview_job: Option<mpsc::Receiver<(String, Result<crate::art::Media>)>>,
    pub selected: usize,
    pub filter: Option<Kind>,
    pub search: String,
    pub visible: Vec<usize>,
    pub page_size: usize,
    pub issue_page: usize,
    pub link_page: usize,
    pub failed: Option<String>,
    focus_after_refresh: Option<String>,
}
impl Workspace {
    pub fn invalid(e: &anyhow::Error) -> Self {
        Self { failed: Some(format!("{e:#}")), ..Self::default() }
    }
    pub fn scanning(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, lib: Library) {
        let (tx, rx) = mpsc::channel();
        self.failed = None;
        self.pending = Some(rx);
        std::thread::spawn(crate::i18n::inherit(move || {
            let result = lib.verify_opened().and_then(|_| catalog::scan(&lib));
            let _ = tx.send(result);
        }));
    }
    fn poll(&mut self) -> Result<bool> {
        let Some(rx) = &self.pending else { return Ok(false) };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("Index worker stopped")),
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
        };
        self.pending = None;
        let prev = self.focus_after_refresh.take().or_else(|| self.current().map(|item| item.path.clone()));
        match result {
            Ok(index) => {
                self.counts.clear();
                for resource in &index.files {
                    *self.counts.entry(resource.kind).or_default() += 1;
                }
                self.index = Some(index);
                self.issue_page = 0;
                self.apply_filter();
                if let Some(key) = prev {
                    self.select_path(&key);
                }
            }
            Err(e) => {
                self.index = None;
                self.visible.clear();
                self.failed = Some(format!("{e:#}"));
                return Err(e);
            }
        }
        Ok(true)
    }
    pub fn current(&self) -> Option<&Resource> {
        self.index.as_ref()?.files.get(*self.visible.get(self.selected)?)
    }
    fn select_path(&mut self, path: &str) -> bool {
        let Some(index) = &self.index else { return false };
        if let Some(i) = self.visible.iter().position(|&i| index.files[i].path == path) {
            self.choose(i);
            return true;
        }
        false
    }
    pub fn choose(&mut self, i: usize) {
        self.selected = i.min(self.visible.len().saturating_sub(1));
        self.link_page = 0;
    }
    pub fn step(&mut self, delta: isize) {
        self.choose(self.selected.saturating_add_signed(delta));
    }
    pub fn jump(&mut self, path: &str) -> Result<()> {
        ensure!(
            self.index.as_ref().is_some_and(|c| c.files.iter().any(|x| x.path == path)),
            tr_format!("找不到资源 {path}", "Missing resource {path}")
        );
        self.filter_by(None);
        self.select_path(path);
        self.tab = Tab::Details;
        Ok(())
    }
    pub fn filter_by(&mut self, kind: Option<Kind>) {
        self.filter = kind;
        self.search.clear();
        self.tab = Tab::Files;
        self.apply_filter()
    }
    pub fn apply_filter(&mut self) {
        self.choose(0);
        let query = self.search.to_lowercase();
        self.visible.clear();
        if let Some(index) = &self.index {
            self.visible.extend(index.files.iter().enumerate().filter_map(|(i, f)| {
                (self.filter.is_none_or(|kind| kind == f.kind)
                    && (query.is_empty() || f.path.to_lowercase().contains(&query)))
                .then_some(i)
            }));
        }
    }
}

impl Nova {
    pub fn in_workspace(&self) -> bool {
        self.workspace.is_some()
            && self.center.is_none()
            && self.return_mode.is_none()
            && self.session.is_none()
            && self.arena.is_none()
    }
    pub fn check_workspace(&self) -> Result<()> {
        self.lib.project_id().context("Workbench project required")?;
        self.lib.verify_opened()
    }
    pub fn show_workspace(&mut self) -> Result<()> {
        ensure!(
            self.busy.is_none()
                && self.return_mode.is_none()
                && self.session.is_none()
                && self.arena.is_none(),
            tr("请等待当前任务结束", "Wait for the current task to finish")
        );
        self.check_workspace()?;
        self.menu = None;
        self.panel.open = false;
        self.drag = None;
        self.typing = false;
        self.composing.clear();
        self.replay = None;
        self.immersive = false;
        self.task_index = None;
        self.status.clear();
        let mut ws = self.workspace.take().unwrap_or_default();
        if !ws.scanning() {
            ws.start(self.lib.clone());
        }
        self.workspace = Some(ws);
        Ok(())
    }
    pub fn poll_workspace(&mut self) -> Result<bool> {
        if !self.in_workspace() {
            return Ok(false);
        }
        if self.builds().is_some() {
            return self.poll_builds();
        }
        if self.versions().is_some() {
            return self.poll_versions();
        }
        if self.inbox().is_some() {
            return self.poll_inbox();
        }
        let changed = self.workspace.as_mut().unwrap().poll()?;
        if changed {
            self.check_workspace()?;
            self.scan()?;
            // Keep the live design's undo stack when files did not change.
            let fresh = crate::design::Design::load(&self.lib)?;
            if self.design.text == fresh.text {
                self.design.active = fresh.active;
                self.design.plan = fresh.plan;
                self.design.flat = fresh.flat;
                self.design.draft_flat = fresh.draft_flat;
            } else {
                self.design = fresh;
            }
        }
        let preview = self.workspace.as_mut().unwrap().update_preview(&self.lib);
        Ok(changed || preview)
    }
    pub fn workspace(&mut self) -> Result<&mut Workspace> {
        self.workspace.as_mut().context("Open the workspace first")
    }
    pub fn workspace_import(&mut self, path: &Path) -> Result<()> {
        ensure!(
            self.versions().is_none() && self.inbox().is_none() && self.builds().is_none(),
            tr("请先返回工作台", "Return to the workspace first")
        );
        self.check_workspace()?;
        ensure!(!self.workspace()?.scanning(), tr("正在索引，请稍候", "Indexing. Try again shortly."));
        ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
        let path = path.to_owned();
        let lib = self.lib.clone();
        let (tx, rx) = mpsc::channel();
        self.busy = Some((rx, std::time::Instant::now()));
        std::thread::spawn(crate::i18n::inherit(move || {
            let result = lib.import(&path, None).map(|name| serde_json::json!({"workspaceImport":name}));
            let _ = tx.send(result);
        }));
        Ok(())
    }
    pub fn after_import(&mut self, file: &str) -> Result<()> {
        self.scan()?;
        if let Some(ws) = self.workspace.as_mut() {
            ws.filter_by(file.starts_with("audio/").then_some(Kind::Audio));
            ws.focus_after_refresh = Some(file.to_owned());
            self.show_workspace()?;
        }
        self.note(tr("已导入项目", "Imported into project"));
        Ok(())
    }
    pub fn workspace_tool(&mut self, module: Module) -> Result<()> {
        use Module::*;
        self.check_workspace()?;
        ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
        match module {
            Assets | Gallery => self.workspace()?.filter_by(None),
            Script => self.workspace()?.jump("scripts/main.js")?,
            Station => self.run_build(package::Action::EditMaps)?,
            Story | World | Survival => self.play_in_editor()?,
            Design | Images | Models | Battle => {
                let k = match module {
                    Images => 1,
                    Models => 2,
                    Battle => 3,
                    _ => 0,
                };
                self.mode(k)?;
                self.workspace = None;
            }
        }
        Ok(())
    }
    pub fn workspace_file(&mut self, reveal: bool) -> Result<()> {
        self.check_workspace()?;
        ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
        let item = self.workspace.as_ref().and_then(Workspace::current).context("Select a resource")?;
        let path = resolve(&self.lib, &item.path)?;
        if reveal {
            return crate::platform::reveal(path);
        }
        let name = item.path.clone();
        match name.as_str() {
            "game.md" | "plan.json" => self.workspace_tool(Module::Design),
            crate::battle::LIVE | crate::battle::DRAFT if !self.nonbattle() => {
                self.workspace_tool(Module::Battle)
            }
            _ if self.entries.iter().any(|e| e.file == name) => {
                self.mode_target(if item.kind == Kind::Image { 1 } else { 2 }, Some(name))?;
                self.workspace = None;
                Ok(())
            }
            _ if item.kind == Kind::Audio => crate::platform::open(path),
            _ if matches!(item.kind, Kind::Script | Kind::Project | Kind::Content) => {
                crate::platform::edit(path)
            }
            _ => crate::platform::reveal(path),
        }
    }
    pub fn workspace_type(&mut self, text: &str) {
        if !self.typing || text.is_empty() {
            return;
        }
        if let Some(panel) = self.workspace.as_mut().and_then(|w| w.inbox.as_mut()) {
            if panel.busy() || panel.reader.is_some() || panel.mode != inbox::Mode::Compose {
                return;
            }
            if self.select_all {
                panel.prompt.clear();
                self.select_all = false;
            }
            panel.prompt.extend(
                text.chars()
                    .filter(|c| !c.is_control())
                    .take(400usize.saturating_sub(panel.prompt.chars().count())),
            );
            return;
        }
        if let Some(panel) = self.workspace.as_mut().and_then(|w| w.versions.as_mut()) {
            if panel.busy() || panel.confirm {
                return;
            }
            if self.select_all {
                panel.note.clear();
                self.select_all = false;
            }
            panel.note.extend(
                text.chars()
                    .filter(|c| !c.is_control())
                    .take(80usize.saturating_sub(panel.note.chars().count())),
            );
            return;
        }
        if let Some(ws) = &mut self.workspace {
            if self.select_all {
                ws.search.clear();
                self.select_all = false;
            }
            ws.search.extend(
                text.chars()
                    .filter(|c| !c.is_control())
                    .take(80usize.saturating_sub(ws.search.chars().count())),
            );
            ws.apply_filter();
        }
    }
    pub fn workspace_key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        if self.builds().is_some() {
            return self.builds_key(key, mods);
        }
        if self.versions().is_some() {
            return self.version_key(key, text, mods);
        }
        if self.inbox().is_some() {
            return self.inbox_key(key, text, mods);
        }
        let shortcut = mods.super_key() || mods.control_key();
        let ws = self.workspace.as_mut().context("Workspace")?;
        if self.typing {
            match key {
                Key::Named(NamedKey::Enter | NamedKey::Escape) if self.composing.is_empty() => {
                    self.typing = false
                }
                Key::Named(NamedKey::Backspace) if self.composing.is_empty() => {
                    if self.select_all {
                        ws.search.clear();
                        self.select_all = false;
                    } else {
                        ws.search.pop();
                    }
                    ws.apply_filter();
                }
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("a") => self.select_all = true,
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("v") => {
                    self.workspace_type(&crate::platform::paste()?)
                }
                _ if !shortcut && self.composing.is_empty() => self.workspace_type(text.unwrap_or("")),
                _ => (),
            }
        } else {
            match key {
                Key::Named(NamedKey::Escape) => ws.tab = Tab::Files,
                Key::Named(NamedKey::F5) => self.play_in_editor()?,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("b") => self.show_builds()?,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("h") => self.show_versions()?,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("p") => self.show_proposals()?,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("r") => self.show_workspace()?,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("f") => {
                    self.typing = true;
                    self.select_all = true;
                    ws.tab = Tab::Files;
                }
                Key::Named(k) if matches!(ws.tab, Tab::Files | Tab::Details) => match k {
                    NamedKey::ArrowUp => ws.step(-1),
                    NamedKey::ArrowDown => ws.step(1),
                    NamedKey::PageUp => ws.step(-(ws.page_size as isize)),
                    NamedKey::PageDown => ws.step(ws.page_size as isize),
                    NamedKey::Enter if ws.current().is_some() => self.workspace_file(false)?,
                    _ => (),
                },
                _ => (),
            }
        }
        Ok(())
    }
}

// Even a previously indexed path must still be local when the user opens it.
fn resolve(lib: &Library, name: &str) -> Result<PathBuf> {
    let mut file = lib.0.clone();
    for part in name.split('/') {
        ensure!(
            !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', ':']),
            "Invalid resource path"
        );
        file.push(part);
        ensure!(!file.symlink_metadata()?.is_symlink(), "Resource path changed");
    }
    ensure!(file.is_file() && workfile::canonical(&file)?.starts_with(&lib.0), "Refresh the index first");
    Ok(file)
}

impl Workspace {
    // One decode at a time. Retain only the selected revision. Rapid key
    // repeats may skip intermediate files and never show a stale preview.
    fn update_preview(&mut self, lib: &Library) -> bool {
        let mut changed = false;
        if let Some(rx) = &self.preview_job {
            match rx.try_recv() {
                Ok(result) => {
                    self.preview = Some(result);
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => self.preview = None,
            }
            self.preview_job = None;
        }
        let Some(file) = self.current().filter(|r| {
            matches!(r.kind, Kind::Model | Kind::Image)
                && r.bytes <= 64 * 1024 * 1024
                && !r.path.to_ascii_lowercase().ends_with(".svg")
        }) else {
            self.preview = None;
            return changed;
        };
        let key = format!("{}-{}", file.id, file.revision);
        if self.preview.as_ref().is_some_and(|(id, _)| *id == key) {
            return changed;
        }
        let (name, revision, kind) = (file.path.clone(), file.revision.clone(), file.kind);
        let lib = lib.clone();
        let (tx, rx) = mpsc::channel();
        self.preview_job = Some(rx);
        std::thread::spawn(move || {
            let load = || {
                use std::io::Read;
                lib.verify_opened()?;
                let mut data = vec![];
                std::fs::File::open(resolve(&lib, &name)?)?
                    .take(64 * 1024 * 1024 + 1)
                    .read_to_end(&mut data)?;
                ensure!(workfile::digest(&data) == revision, "Refresh the resource index");
                crate::art::Media::decode(&name, kind == Kind::Image, data)
            };
            let _ = tx.send((key, load()));
        });
        changed
    }
    pub fn media(&self, file: &Resource) -> Option<&crate::art::Media> {
        let (key, media) = self.preview.as_ref()?;
        if *key == format!("{}-{}", file.id, file.revision) { media.as_ref().ok() } else { None }
    }
}
