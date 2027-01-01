//! Project history is a workspace page. Scanning, hashing and restoration
//! run on one worker at a time. Recreate all editor state after a restore.
use super::*;
use crate::workfile::history::{self, Comparison, Timeline};

#[derive(Default)]
pub struct Versions {
    pub list: Timeline,
    pub comparison: Option<Comparison>,
    pub selected: usize,
    pub size: usize,
    pub diff_size: usize,
    pub change: usize,
    pub details: bool,
    pub confirm: bool,
    pub note: String,
    pub error: Option<String>,
    pending: Option<mpsc::Receiver<Result<Reply>>>,
}
pub enum Request {
    Load,
    Compare(String),
    Save,
    Restore,
}
enum Reply {
    Loaded(Timeline, usize, Result<Option<Comparison>>, bool),
    Restored(usize),
}
impl Versions {
    pub fn wait_on_close(&mut self) -> Result<()> {
        if let Some(worker) = self.pending.take() {
            worker.recv()??;
        }
        Ok(())
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn count(&self) -> usize {
        self.comparison.as_ref().map_or(0, |c| c.changes.len())
    }
    pub fn name(&self) -> Option<String> {
        self.list.snapshots.get(self.selected).map(|x| x.id.clone())
    }
    fn submit(&mut self, lib: Library, request: Request) -> Result<()> {
        if self.busy() {
            return Ok(());
        }
        let note = self.note.clone();
        let selected = self.name();
        let expected = self.comparison.as_ref().map(|c| (c.snapshot.clone(), c.current_revision.clone()));
        if matches!(request, Request::Restore) {
            ensure!(
                self.confirm
                    && self.count() > 0
                    && expected.as_ref().is_some_and(|(id, _)| Some(id) == selected.as_ref()),
                "Compare changes before restoring"
            );
        }
        self.confirm = false;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(crate::i18n::inherit(move || {
            let run = || -> Result<Reply> {
                let save = matches!(request, Request::Save);
                let wanted = match request {
                    Request::Load => selected,
                    Request::Compare(id) => Some(id),
                    Request::Save => Some(history::snapshot(&lib, &note)?.id),
                    Request::Restore => {
                        let (id, revision) = expected.context("Restore preview missing")?;
                        return Ok(Reply::Restored(history::restore(&lib, &id, &revision)?.changed));
                    }
                };
                let list = history::list(&lib)?;
                let chosen = list
                    .snapshots
                    .iter()
                    .find(|item| Some(&item.id) == wanted.as_ref())
                    .or_else(|| list.snapshots.first());
                let selected =
                    chosen.and_then(|c| list.snapshots.iter().position(|x| x.id == c.id)).unwrap_or(0);
                let comparison = chosen.map(|item| history::diff(&lib, &item.id)).transpose();
                Ok(Reply::Loaded(list, selected, comparison, save))
            };
            let _ = tx.send(run());
        }));
        Ok(())
    }
}
impl Nova {
    pub fn versions(&self) -> Option<&Versions> {
        self.workspace.as_ref()?.versions.as_ref()
    }
    pub fn versions_mut(&mut self) -> Result<&mut Versions> {
        self.workspace()?.versions.as_mut().context("Open project history first")
    }
    pub fn show_versions(&mut self) -> Result<()> {
        self.check_workspace()?;
        ensure!(
            self.busy.is_none() && !self.workspace()?.scanning(),
            tr("请稍候，正在读取项目", "Project is busy. Try again shortly.")
        );
        self.workspace()?.versions = Some(Versions::default());
        self.version_request(Request::Load)
    }
    pub fn version_request(&mut self, request: Request) -> Result<()> {
        if self.versions_mut()?.busy() {
            return Ok(());
        }
        self.typing = false;
        self.composing.clear();
        self.status.clear();
        let lib = self.lib.clone();
        self.versions_mut()?.submit(lib, request)
    }
    pub fn version_select(&mut self, i: usize) -> Result<()> {
        let panel = self.versions_mut()?;
        if panel.busy() || panel.confirm {
            return Ok(());
        }
        let Some(item) = panel.list.snapshots.get(i) else { return Ok(()) };
        let id = item.id.clone();
        panel.details = true;
        self.version_request(Request::Compare(id))
    }
    pub fn version_back(&mut self) -> Result<()> {
        let panel = self.versions_mut()?;
        if panel.busy() {
            return Ok(());
        }
        if panel.confirm {
            panel.confirm = false;
        } else {
            self.workspace()?.versions = None;
            self.show_workspace()?;
        }
        Ok(())
    }
    pub(super) fn poll_versions(&mut self) -> Result<bool> {
        let panel = self.versions_mut()?;
        let Some(rx) = &panel.pending else { return Ok(false) };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(_) => Err(anyhow::anyhow!("History worker stopped")),
        };
        panel.pending = None;
        match result {
            Ok(Reply::Loaded(list, selected, comparison, save)) => {
                panel.list = list;
                panel.selected = selected;
                match comparison {
                    Ok(diff) => panel.comparison = diff,
                    Err(e) => {
                        panel.comparison = None;
                        panel.details = false;
                        panel.error = Some(tr_format!(
                            "快照不可用，请选择其他快照 · {e:#}",
                            "Choose another snapshot · {e:#}"
                        ));
                    }
                }
                panel.change = 0;
                if save {
                    panel.note.clear();
                    panel.details = false;
                }
            }
            Ok(Reply::Restored(n)) => {
                self.reload_workspace()?;
                self.note(tr_format!(
                    "已恢复 {n} 个文件，恢复前的版本已保存",
                    "Restored {n} files. Previous version saved."
                ));
            }
            Err(e) => {
                panel.comparison = None;
                panel.error = Some(format!("{e:#}"));
                panel.details = false;
            }
        }
        Ok(true)
    }
    // A successful replacement invalidates all cached editors. If the
    // directory changed again, don't leave any stale tools accessible.
    pub(super) fn reload_workspace(&mut self) -> Result<()> {
        let reload = (|| -> Result<()> {
            self.check_workspace()?;
            self.switch_project(self.lib.clone())?;
            if !self.in_workspace() {
                self.show_workspace()?;
            }
            Ok(())
        })();
        if reload.is_err() {
            self.workspace = None;
            self.show_center(true)?;
        }
        reload
    }
    pub(super) fn version_key(
        &mut self,
        key: &Key,
        text: Option<&str>,
        mods: ModifiersState,
    ) -> Result<()> {
        let panel = self.versions().context("Project history")?;
        if panel.busy() {
            return Ok(());
        }
        if !self.composing.is_empty() {
            return Ok(());
        }
        let shortcut = mods.control_key() || mods.super_key();
        if panel.confirm {
            if *key == Key::Named(NamedKey::Escape) {
                self.version_back()?
            }
            return Ok(());
        }
        if self.typing {
            match key {
                Key::Named(NamedKey::Escape) => self.typing = false,
                Key::Named(NamedKey::Enter) => self.version_request(Request::Save)?,
                Key::Named(NamedKey::Backspace) => {
                    if self.select_all {
                        self.versions_mut()?.note.clear();
                        self.select_all = false;
                    } else {
                        self.versions_mut()?.note.pop();
                    }
                }
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("a") => self.select_all = true,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("v") => {
                    self.workspace_type(&crate::platform::paste()?)
                }
                _ if !shortcut => self.workspace_type(text.unwrap_or("")),
                _ => (),
            }
        } else {
            match key {
                Key::Named(NamedKey::Escape) => self.version_back()?,
                Key::Named(NamedKey::ArrowLeft) => self.versions_mut()?.details = false,
                Key::Named(NamedKey::ArrowRight) => self.versions_mut()?.details = true,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("r") => {
                    self.version_request(Request::Load)?
                }
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("s") => {
                    self.version_request(Request::Save)?
                }
                Key::Named(k) => {
                    let (page, n, current) = if panel.details {
                        (panel.diff_size, panel.count(), panel.change)
                    } else {
                        (panel.size, panel.list.snapshots.len(), panel.selected)
                    };
                    let delta = match k {
                        NamedKey::ArrowUp => -1,
                        NamedKey::ArrowDown => 1,
                        NamedKey::PageUp => -(page as isize),
                        NamedKey::PageDown => page as isize,
                        _ => return Ok(()),
                    };
                    let next = current.saturating_add_signed(delta).min(n.saturating_sub(1));
                    if panel.details {
                        self.versions_mut()?.change = next;
                    } else {
                        self.version_select(next)?;
                        self.versions_mut()?.details = false;
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }
}
