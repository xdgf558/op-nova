//! Project center. History belongs to the editor, never to the game.
mod recent;
#[cfg(test)]
mod tests;
use crate::{
    i18n::tr,
    library::{self, Library},
    studio::Nova,
    workfile::{self, history::Recovery, manage},
};
use anyhow::{Context, Result, ensure};
pub use recent::Recent;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};
use winit::keyboard::{Key, ModifiersState, NamedKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Create,
    Rename,
    Duplicate,
    Backup,
    Upgrade,
}
impl Op {
    pub fn label(self) -> &'static str {
        match self {
            Op::Create => tr("新建项目", "New project"),
            Op::Rename => tr("重命名", "Rename"),
            Op::Duplicate => tr("复制", "Duplicate"),
            Op::Backup => tr("备份", "Back up"),
            Op::Upgrade => tr("升级副本", "Upgrade copy"),
        }
    }
}

#[derive(Clone)]
pub struct Form {
    pub action: Op,
    pub name: String,
    pub parent: PathBuf,
    pub template: usize,
    source: Option<Recent>,
}

fn default_parent() -> PathBuf {
    library::data_dir(&library::home().join("Documents"), "Projects")
}

fn check_folder(name: &str) -> Result<()> {
    let first = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            first
                .strip_prefix(prefix)
                .is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
        });
    ensure!(
        !device
            && !name.starts_with('.')
            && !name.ends_with('.')
            && name.len() <= 200
            && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            && crate::play::valid(name, 80),
        tr(
            "请使用有效的文件夹名称，不能含路径或保留字符",
            "Enter a valid folder name without path separators or reserved characters"
        )
    );
    Ok(())
}

impl Form {
    fn run(self) -> Result<(Op, Value)> {
        let name = self.name.trim();
        if self.action == Op::Rename {
            let row = self.source.context("Select a project")?;
            let lib = row.resolve()?;
            ensure!(row.id.is_some(), "Upgrade this project first");
            return Ok((self.action, manage::rename(&lib, name, row.id.as_deref(), Some(&row.directory))?));
        }
        check_folder(name)?;
        if self.parent == default_parent() {
            fs::create_dir_all(&self.parent)?;
        }
        let path = self.parent.join(name);
        let report = if self.action == Op::Create {
            manage::create(&path, manage::TEMPLATES[self.template], Some(name))?
        } else {
            let source = self.source.context("Select a project")?.resolve()?;
            let op = match self.action {
                Op::Duplicate => "duplicate",
                Op::Backup => "backup",
                Op::Upgrade => "upgrade",
                _ => unreachable!(),
            };
            manage::copy(&source, &path, op, Some(name))?
        };
        Ok((self.action, report))
    }
}

pub enum Complete {
    Form(Op, Value),
    Recovered(Recovery),
}
pub struct Center {
    pub home: bool,
    pub items: Vec<Recent>,
    pub selected: usize,
    pub page_size: usize,
    pub form: Option<Form>,
    pub recovery: Option<Recovery>,
    pub worker: Option<mpsc::Receiver<Result<Complete>>>,
}

impl Center {
    pub fn current(&self) -> Option<&Recent> {
        self.items.get(self.selected)
    }
    pub fn step(&mut self, delta: isize) {
        self.selected = self.selected.saturating_add_signed(delta).min(self.items.len().saturating_sub(1));
    }
    pub fn edit_recent(&mut self, pin: bool) -> Result<()> {
        let row = self.current().context("Select a project")?.clone();
        self.items = recent::edit(&row, pin)?;
        if pin {
            self.selected = self.items.iter().position(|r| r.path == row.path).unwrap_or(0);
        }
        self.step(0);
        Ok(())
    }
}

impl Nova {
    pub fn remember_project(&mut self) {
        self.track_recent = true;
        if let Err(e) = recent::record(&self.lib) {
            self.report(Err(e));
        }
    }
    pub fn show_center(&mut self, home: bool) -> Result<()> {
        ensure!(
            self.busy.is_none()
                && self.session.is_none()
                && self.arena.is_none()
                && self.return_mode.is_none(),
            tr("结束当前任务后再切换项目", "Finish the current task before switching projects")
        );
        self.menu = None;
        self.panel.open = false;
        self.typing = false;
        self.composing.clear();
        self.drag = None;
        self.status.clear();
        if !home && !self.track_recent {
            self.remember_project();
        }
        let items = match recent::load() {
            Ok(items) => items,
            Err(e) => {
                self.report(Err(e));
                Vec::new()
            }
        };
        let selected = if home { 0 } else { items.iter().position(|r| r.path == self.lib.0).unwrap_or(0) };
        self.center =
            Some(Center { home, items, selected, page_size: 1, form: None, recovery: None, worker: None });
        self.track_recent = true;
        Ok(())
    }
    pub fn leave_center(&mut self) -> Result<()> {
        let Some(center) = &mut self.center else { return Ok(()) };
        if center.worker.is_some() {
            return Ok(());
        }
        self.typing = false;
        self.composing.clear();
        self.status.clear();
        if center.recovery.take().is_some() || center.form.take().is_some() {
            return Ok(());
        }
        if center.home {
            return self.switch_project(Library::open(&library::default_dir(), true)?);
        }
        workfile::verify_identity(&self.lib, &self.opened_directory, self.lib.project_id())?;
        self.center = None;
        Ok(())
    }
    pub fn center_open(&mut self) -> Result<()> {
        let row = self.center.as_ref().and_then(|c| c.current()).context("Select a project")?;
        if row.id.is_none() && (row.kind == "existing" || crate::existing::scan::external(&row.path)) {
            ensure!(
                workfile::canonical(&row.path)? == row.path
                    && workfile::directory_id(&row.path)? == row.directory
                    && crate::existing::scan::external(&row.path),
                tr("目录已改变，请重新打开文件夹", "Project changed. Choose the folder again.")
            );
            return self.switch_project(Library::at(row.path.clone()));
        }
        if let Some(recovery) = Recovery::load(&Library::at(row.path.clone()))? {
            ensure!(
                row.directory == recovery.directory() && row.id.as_deref() == Some(recovery.id()),
                tr("目录已改变，请重新打开文件夹", "Project changed. Choose the folder again.")
            );
            return self.offer_recovery(recovery);
        }
        self.switch_project(Library::existing(&row.path, &row.directory, row.id.as_deref())?)
    }
    pub(crate) fn offer_recovery(&mut self, ticket: Recovery) -> Result<()> {
        if self.center.is_none() {
            self.show_center(false)?;
        }
        let c = self.center.as_mut().context("Open the project center")?;
        c.form = None;
        c.recovery = Some(ticket);
        self.status.clear();
        self.typing = false;
        Ok(())
    }
    pub fn start_recovery(&mut self) -> Result<()> {
        let center = self.center.as_mut().context("Project center")?;
        ensure!(center.worker.is_none(), "Busy");
        let ticket = center.recovery.clone().context("Recovery required")?;
        let (tx, rx) = mpsc::channel();
        center.worker = Some(rx);
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(ticket.rollback().map(|_| Complete::Recovered(ticket)));
        }));
        Ok(())
    }
    pub fn center_check(&mut self) -> Result<()> {
        if self.center.as_ref().and_then(|c| c.current()).is_some_and(|r| r.kind == "existing") {
            return self.center_open();
        }
        let c = self.center.as_mut().context("Project center")?;
        let lib = c.current().context("Select a project")?.resolve()?;
        let info = workfile::inspect(&lib)?;
        crate::references::paths(&lib)?;
        if matches!(info["kind"].as_str(), Some("script")) {
            crate::portable::has_content(&lib)?;
        }
        c.items = recent::record(&lib)?;
        c.selected = c.items.iter().position(|r| r.path == lib.0).unwrap_or(0);
        self.note(if info["draftChanged"] == true {
            tr("可读取工程 · 设计稿已更改", "Project readable · Draft changed")
        } else {
            tr("工程文件检查通过", "Project files checked")
        });
        Ok(())
    }
    pub fn center_form(&mut self, action: Op) -> Result<()> {
        let c = self.center.as_mut().context("Project center")?;
        let mut form = Form {
            action,
            template: 0,
            name: tr("我的游戏", "My game").into(),
            parent: default_parent(),
            source: None,
        };
        if action != Op::Create {
            let row = c.current().context("Select a project")?;
            ensure!(
                row.kind != "existing" && (row.id.is_some() || !crate::existing::scan::external(&row.path)),
                tr("已有游戏请直接打开", "Open the existing game directly")
            );
            form.parent = row.path.parent().context("Missing parent")?.to_owned();
            form.name = match action {
                Op::Upgrade => format!("{} 0.5", row.name),
                Op::Duplicate => format!("{} {}", row.name, tr("副本", "copy")),
                Op::Backup => format!(
                    "{} {} {}",
                    row.name,
                    tr("备份", "backup"),
                    library::stamp().split('-').next().unwrap()
                ),
                _ => row.name.clone(),
            };
            form.source = Some(row.clone());
        }
        c.form = Some(form);
        self.status.clear();
        self.composing.clear();
        self.typing = true;
        self.select_all = true;
        Ok(())
    }
    pub fn center_submit(&mut self) -> Result<()> {
        let c = self.center.as_mut().context("Project center")?;
        ensure!(c.worker.is_none() && self.composing.is_empty(), tr("请先完成输入", "Finish typing first"));
        let work = c.form.clone().context("No action")?;
        let (tx, rx) = mpsc::channel();
        c.worker = Some(rx);
        self.status.clear();
        self.typing = false;
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(work.run().map(|(op, v)| Complete::Form(op, v)));
        }));
        Ok(())
    }
    pub fn poll_center(&mut self) -> Result<bool> {
        let c = self.center.as_mut().context("Project center")?;
        let Some(worker) = &c.worker else { return Ok(false) };
        let result = match worker.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("Project worker stopped")),
        };
        c.worker = None;
        if result.is_err() {
            self.typing = c.form.is_some();
        }
        let (op, info) = match result? {
            Complete::Form(op, v) => (op, v),
            Complete::Recovered(ticket) => {
                c.recovery = None;
                let lib = Library::existing(&ticket.path, ticket.directory(), Some(ticket.id()))?;
                self.switch_project(lib)?;
                self.note(tr("已回退到恢复操作前的版本", "Rolled back to the pre-restore version"));
                return Ok(true);
            }
        };
        let path = Path::new(info["project"].as_str().context("Missing project path")?);
        c.form = None;
        match op {
            Op::Backup => self.note(tr_format!("备份已保存到 {}", "Backup saved to {}", path.display())),
            Op::Rename => {
                if path == self.lib.0
                    && let Some(active) = &mut self.design.active
                {
                    active.meta = serde_json::from_value(info["manifest"].clone())?;
                }
                c.items = recent::record(&Library::at(path.to_owned()))?;
                c.selected = c.items.iter().position(|r| r.path == path).unwrap_or(0);
                self.note(tr("显示名称已更新，文件夹位置不变", "Display name updated. Folder unchanged."));
            }
            _ => {
                let id = info["manifest"]["projectId"].as_str().context("Missing new project identity")?;
                self.switch_project(Library::existing(path, &workfile::directory_id(path)?, Some(id))?)?
            }
        }
        Ok(true)
    }
    pub fn center_type(&mut self, text: &str) {
        if !self.typing || text.is_empty() {
            return;
        }
        if let Some(c) = &mut self.center
            && c.worker.is_none()
            && let Some(f) = &mut c.form
        {
            if self.select_all {
                f.name.clear();
                self.select_all = false;
            }
            f.name.extend(
                text.chars()
                    .filter(|ch| !ch.is_control())
                    .take(80usize.saturating_sub(f.name.chars().count())),
            );
        }
    }
    pub fn center_key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        let c = self.center.as_mut().context("Project center")?;
        if c.worker.is_some() {
            return Ok(());
        }
        if *key == Key::Named(NamedKey::Escape) {
            return self.leave_center();
        }
        if c.recovery.is_some() {
            return Ok(());
        }
        let shortcut = mods.super_key() || mods.control_key();
        if let Some(f) = &mut c.form {
            match key {
                Key::Named(NamedKey::Enter) if self.composing.is_empty() => self.center_submit()?,
                Key::Named(NamedKey::Backspace) if self.composing.is_empty() => {
                    if self.select_all {
                        f.name.clear();
                        self.select_all = false;
                    } else {
                        f.name.pop();
                    }
                }
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("a") => self.select_all = true,
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("v") => {
                    self.center_type(&crate::platform::paste()?)
                }
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("c") => {
                    crate::tools::copy(&f.name)?
                }
                _ if !shortcut && self.composing.is_empty() => self.center_type(text.unwrap_or("")),
                _ => (),
            }
        } else {
            match key {
                Key::Named(NamedKey::ArrowUp) => c.step(-1),
                Key::Named(NamedKey::ArrowDown) => c.step(1),
                Key::Named(NamedKey::PageUp) => c.step(-(c.page_size as isize)),
                Key::Named(NamedKey::PageDown) => c.step(c.page_size as isize),
                Key::Named(NamedKey::Enter) if c.current().is_some() => self.center_open()?,
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("n") => {
                    self.center_form(Op::Create)?
                }
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("o") => self.choose(true)?,
                _ => (),
            }
        }
        Ok(())
    }
}
