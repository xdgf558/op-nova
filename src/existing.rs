//! Attach to an existing game without adopting, executing or rewriting it.
mod change;
pub mod scope;
use scope::Scope;
pub mod scan;
#[cfg(test)]
mod tests;
use crate::{i18n::tr, library::Library, platform, studio::Nova, workfile};
use anyhow::{Context, Result, ensure};
use change::{Base, Proposal, Request};
use scan::Report;
use std::{path::Path, sync::mpsc};
use winit::keyboard::ModifiersState;
use winit::keyboard::{Key, NamedKey};

pub fn inspection(text: &str) -> bool {
    let s = text.to_lowercase();
    let limited = scope::NO_EDIT.iter().any(|v| {
        s.match_indices(v).any(|(at, _)| {
            let before = &s[..at];
            let after = &s[at + v.len()..];
            let scope = after
                .split(['，', ',', '。', '!', '！', ';', '；', '\n'])
                .next()
                .unwrap_or_default()
                .trim_matches(|c: char| c.is_whitespace() || c == '.');
            let change = [
                "修复", "修改", "增加", "调整", "新增", "添加", "完善", "fix ", "change ", "add ",
                "update ",
            ]
            .iter()
            .any(|intent| before.contains(intent));
            !change
                || scope.is_empty()
                || [
                    "任何",
                    "代码",
                    "项目",
                    "原件",
                    "anything",
                    "the project",
                    "any files",
                    "the code",
                    "for now",
                    "yet",
                    "any code",
                    "the files",
                    "right now",
                ]
                .iter()
                .any(|all| scope.starts_with(all))
        })
    });
    limited
        || s.contains("read only")
        || s.contains("read-only")
        || s.contains("只读")
        || [
            "先不要开工",
            "先别开工",
            "先不要开发",
            "只读检查",
            "只检查",
            "只看进度",
            "暂时不改",
            "先别动",
            "只分析",
            "只评估",
            "不做修改",
            "no changes",
        ]
        .iter()
        .any(|v| s.contains(v))
        || ([
            "检查",
            "看看",
            "查看",
            "梳理",
            "分析",
            "评估",
            "汇总",
            "进展如何",
            "进度如何",
            "到哪",
            "review",
            "check",
            "summarize",
        ]
        .iter()
        .any(|v| s.contains(v))
            && [
                "开发情况",
                "开发进度",
                "开发现状",
                "当前项目",
                "这个项目",
                "已有项目",
                "项目结构",
                "现有项目",
                "project status",
                "project progress",
                "existing project",
            ]
            .iter()
            .any(|v| s.contains(v)))
}

pub fn editor(path: &Path, seed: bool) -> Result<Library> {
    if !seed && scan::external(path) {
        return Ok(Library::at(workfile::canonical(path)?));
    }
    Library::open(path, seed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Overview,
    Brief,
    Files,
    Consent,
    Review,
    Confirm,
    Applied,
}
enum Completion {
    Scan(Report),
    Suggested(Scope),
    Review(Proposal),
}
pub struct Panel {
    pub external: bool,
    pub step: Step,
    pub report: Report,
    pub page: usize,
    pub pages: usize,
    pub filter: String,
    pub scope: Scope,
    pub brief: String,
    pub caret: usize,
    pub follow_caret: bool,
    pub file_order: Vec<usize>,
    pub request: Option<Request>,
    pub proposal: Option<Proposal>,
    pending: Option<mpsc::Receiver<Result<Completion>>>,
    pub summary: Vec<String>,
    base: Base,
}
impl Panel {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn go(&mut self, next: Step) {
        self.step = next;
        self.page = 0;
        self.pages = 0;
    }
    fn worker(&mut self, task: impl FnOnce() -> Result<Completion> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(task());
        }));
    }
    pub fn next_page(&mut self, delta: isize) {
        self.page = self.page.saturating_add_signed(delta).min(self.pages.saturating_sub(1));
    }
    pub fn matches(&self, path: &str) -> bool {
        self.filter.is_empty() || path.to_lowercase().contains(&self.filter)
    }
    pub fn select(&mut self, index: usize, edit: bool) -> Result<()> {
        ensure!(self.step == Step::Files && !self.busy(), "Not selecting files");
        let path = &self.report.sources.get(index).context("Source list changed")?.path;
        if self.scope.choices.get(path).is_none_or(|c| c.edit != edit) {
            scope::check_access(&self.brief, path, edit)?;
        }
        self.scope.toggle(path, edit)
    }
    fn show_files(&mut self) {
        self.request = None;
        self.filter.clear();
        self.file_order = (0..self.report.sources.len()).collect();
        self.file_order.sort_by_key(|i| !self.scope.choices.contains_key(&self.report.sources[*i].path));
        self.go(Step::Files)
    }
    fn set_brief(&mut self, value: &str, all: bool, backspace: bool) -> Result<()> {
        ensure!(self.step == Step::Brief && !self.busy(), "Not editing the request");
        let mut text = if all { String::new() } else { self.brief.clone() };
        let mut at = if all { 0 } else { self.caret };
        if backspace && at > 0 {
            at = text[..at].char_indices().next_back().unwrap().0;
            text.remove(at);
        }
        let value = value.replace("\r\n", "\n").replace('\r', "\n").replace('\t', " ");
        ensure!(!value.chars().any(|c| c != '\n' && c.is_control()), "Invalid text");
        text.insert_str(at, &value);
        ensure!(
            text.chars().count() <= 1500,
            tr("需求最多 1500 字", "Limit the request to 1,500 characters")
        );
        self.caret = at + value.len();
        self.follow_caret = true;
        self.brief = text;
        self.scope = Scope::default();
        Ok(())
    }
    pub fn local_only(&self) -> bool {
        scope::local_only(&self.brief, &self.report.sources)
    }
    fn start(&mut self, automatic: bool) -> Result<()> {
        ensure!(self.step == Step::Brief && !self.busy(), "No active request");
        ensure!(!self.brief.trim().is_empty(), tr("请先填写需求", "Describe the change first"));
        if self.local_only() {
            self.scope = Scope::default();
            self.go(Step::Overview);
            return Ok(());
        }
        if !automatic {
            self.show_files();
            return Ok(());
        }
        let base = self.base.clone();
        let items = self.report.sources.clone();
        let partial = self.report.partial;
        let brief = self.brief.clone();
        self.worker(move || scope::recommend(&base, &items, &brief, partial).map(Completion::Suggested));
        Ok(())
    }
    fn prepare(&mut self) -> Result<()> {
        ensure!(self.step == Step::Files && !self.busy(), "No active file selection");
        self.request = Some(Request::prepare(&self.base, &self.scope, self.brief.clone())?);
        self.go(Step::Consent);
        Ok(())
    }
    fn poll(&mut self) -> Result<bool> {
        let Some(receiver) = &self.pending else { return Ok(false) };
        let result = match receiver.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(_) => Err(anyhow::anyhow!("Task stopped")),
        };
        self.pending = None;
        match result? {
            Completion::Scan(report) => {
                self.summary = report.summary();
                self.report = report;
            }
            Completion::Suggested(scope) => {
                self.base.check()?;
                self.scope = scope;
                self.show_files();
                ensure!(
                    self.scope.can_edit(),
                    tr(
                        "未找到明确目标，请修改需求或手动选择文件",
                        "No clear match. Edit the request or choose files."
                    )
                );
                self.prepare()?;
            }
            Completion::Review(proposal) => {
                self.base.check()?;
                self.proposal = Some(proposal);
                self.go(Step::Review);
            }
        }
        Ok(true)
    }
}
impl Nova {
    pub fn inspect_game(&mut self) -> Result<()> {
        ensure!(self.busy.is_none() && self.existing.as_ref().is_none_or(|p| !p.busy()), "Task running");
        let base = Base::new(&self.lib, &self.opened_directory);
        base.check()?;
        let mut panel = Panel {
            external: self.external_game,
            step: Step::Overview,
            report: Report::default(),
            page: 0,
            pages: 1,
            filter: String::new(),
            scope: Scope::default(),
            brief: String::new(),
            caret: 0,
            follow_caret: true,
            file_order: vec![],
            request: None,
            proposal: None,
            pending: None,
            summary: vec![],
            base: base.clone(),
        };
        let root = self.lib.0.clone();
        panel.worker(move || {
            base.check()?;
            let report = Report::inspect(&root)?;
            base.check()?;
            Ok(Completion::Scan(report))
        });
        self.status.clear();
        self.typing = false;
        self.composing.clear();
        self.menu = None;
        self.existing = Some(panel);
        Ok(())
    }
    pub fn poll_existing(&mut self) -> Result<bool> {
        self.existing.as_mut().context("No project")?.poll()
    }
    pub fn existing_panel(&mut self) -> Result<&mut Panel> {
        let p = self.existing.as_mut().context("No project")?;
        ensure!(!p.busy(), tr("请等待任务完成", "Wait for the task to finish"));
        Ok(p)
    }
    pub fn existing_back(&mut self) -> Result<()> {
        self.status.clear();
        let p = self.existing_panel()?;
        match p.step {
            Step::Overview if p.external => return self.show_center(true),
            Step::Overview => self.existing = None,
            Step::Brief => p.go(Step::Overview),
            Step::Files | Step::Consent => {
                p.request = None;
                p.go(Step::Brief);
                p.follow_caret = true;
            }
            Step::Review => {
                p.proposal = None;
                p.show_files()
            }
            Step::Confirm => p.go(Step::Review),
            Step::Applied => self.inspect_game()?,
        }
        Ok(())
    }
    pub fn existing_open_child(&mut self) -> Result<()> {
        let p = self.existing_panel()?;
        ensure!(p.step == Step::Overview, "Overview required");
        p.base.check()?;
        let (path, id) = p.report.nested.as_ref().context("No subproject")?.clone();
        ensure!(
            workfile::canonical(&path)? == path && workfile::directory_id(&path)? == id,
            "Project changed"
        );
        let meta = workfile::manifest(&Library::at(path.clone()))?.context("Missing nova.json")?;
        let lib = Library::existing(&path, &id, Some(&meta.project_id))?;
        self.switch_project(lib)
    }
    pub fn adjust_scope(&mut self) -> Result<()> {
        self.status.clear();
        let p = self.existing_panel()?;
        match p.step {
            Step::Brief => p.start(false)?,
            Step::Consent => p.show_files(),
            _ => (),
        }
        Ok(())
    }
    pub fn existing_filter(&mut self) -> Result<()> {
        let p = self.existing_panel()?;
        if !p.filter.is_empty() {
            p.filter.clear();
            p.page = 0
        } else if let Some(value) = platform::ask(tr("搜索文件名或目录", "Filter by filename or folder"))?
        {
            p.filter = value.to_lowercase();
            p.page = 0;
        }
        Ok(())
    }
    pub fn existing_next(&mut self) -> Result<()> {
        self.status.clear();
        let p = self.existing_panel()?;
        p.base.check()?;
        match p.step {
            Step::Overview => p.go(Step::Brief),
            Step::Brief => p.start(true)?,
            Step::Files => p.prepare()?,
            Step::Consent => {
                ensure!(p.page + 1 == p.pages, tr("请先核对剩余内容", "Review the remaining pages first"));
                let req = p.request.as_ref().context("Missing request")?.clone();
                p.worker(move || Ok(Completion::Review(req.propose()?)));
            }
            Step::Review => {
                ensure!(
                    p.page + 1 == p.pages,
                    tr("请先核对剩余差异", "Review the remaining changes first")
                );
                p.go(Step::Confirm);
            }
            Step::Confirm => {
                ensure!(p.page + 1 == p.pages, tr("请先核对剩余内容", "Review the remaining pages first"));
                p.proposal.as_ref().context("Missing proposal")?.apply()?;
                p.go(Step::Applied);
                if self.lib.project_id().is_some() {
                    self.design.active = workfile::active(&self.lib)?;
                    if self.in_workspace() {
                        self.show_workspace()?;
                    }
                }
            }
            Step::Applied => self.inspect_game()?,
        }
        Ok(())
    }
    pub fn existing_input(&mut self, value: &str, backspace: bool) -> Result<()> {
        let all = self.select_all;
        let p = self.existing_panel()?;
        if p.step == Step::Brief {
            p.set_brief(value, all, backspace)?;
            self.status.clear();
            self.select_all = false;
        }
        Ok(())
    }
    pub fn existing_key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        if self.existing.as_ref().is_none_or(|p| p.busy()) {
            return Ok(());
        }
        if !self.composing.is_empty() {
            return Ok(());
        }
        if *key == Key::Named(NamedKey::Escape) {
            self.select_all = false;
            return self.existing_back();
        }
        let shortcut = mods.super_key() || mods.control_key();
        if self.existing_panel()?.step == Step::Brief {
            match key {
                Key::Named(NamedKey::Enter) if shortcut => self.existing_next()?,
                Key::Named(NamedKey::Enter) => self.existing_input("\n", false)?,
                Key::Named(NamedKey::Backspace) => self.existing_input("", true)?,
                Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::Home | NamedKey::End) => {
                    let p = self.existing_panel()?;
                    p.caret = match key {
                        Key::Named(NamedKey::ArrowLeft) => {
                            p.brief[..p.caret].char_indices().next_back().map_or(0, |v| v.0)
                        }
                        Key::Named(NamedKey::ArrowRight) => {
                            p.caret + p.brief[p.caret..].chars().next().map_or(0, char::len_utf8)
                        }
                        Key::Named(NamedKey::Home) => 0,
                        _ => p.brief.len(),
                    };
                    p.follow_caret = true;
                    self.select_all = false;
                }
                Key::Named(NamedKey::PageUp) => self.existing_panel()?.next_page(-1),
                Key::Named(NamedKey::PageDown) => self.existing_panel()?.next_page(1),
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("a") => self.select_all = true,
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("c") => {
                    crate::tools::copy(&self.existing_panel()?.brief)?
                }
                Key::Character(k) if shortcut && k.eq_ignore_ascii_case("v") => {
                    self.existing_input(&platform::paste()?, false)?
                }
                _ if !shortcut && text.is_some_and(|s| !s.is_empty()) => {
                    self.existing_input(text.unwrap(), false)?
                }
                _ => (),
            }
            return Ok(());
        }
        match key {
            Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => self.existing_panel()?.next_page(-1),
            Key::Named(NamedKey::ArrowRight | NamedKey::PageDown) => self.existing_panel()?.next_page(1),
            _ => (),
        }
        Ok(())
    }
}
