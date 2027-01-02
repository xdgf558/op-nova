//! Attach to an existing game without adopting, executing or rewriting it.
mod change;
pub mod scan;
#[cfg(test)]
mod tests;
use crate::{i18n::tr, library::Library, platform, studio::Nova, workfile};
use anyhow::{Context, Result, ensure};
use change::{Base, Proposal, Request};
use scan::Report;
use std::{collections::BTreeSet, path::Path, sync::mpsc};
use winit::keyboard::{Key, NamedKey};

pub fn inspection(text: &str) -> bool {
    let s = text.to_lowercase();
    let limited = [
        "不要修改",
        "不要动代码",
        "不要改代码",
        "别改代码",
        "do not modify",
        "do not edit",
        "don't change",
        "don't edit",
        "do not change",
        "don't modify",
    ]
    .iter()
    .any(|v| {
        let Some((before, after)) = s.split_once(v) else { return false };
        let scope = after.trim();
        let change =
            ["修复", "修改", "增加", "调整", "新增", "添加", "完善", "fix ", "change ", "add ", "update "]
                .iter()
                .any(|intent| before.contains(intent));
        !change
            || scope.is_empty()
            || ["任何", "代码", "项目", "原件", "anything", "the project", "any files", "the code"]
                .iter()
                .any(|all| scope.starts_with(all))
    });
    limited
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
            "read only",
            "read-only",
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
    Files,
    Consent,
    Review,
    Confirm,
    Applied,
}
enum Completion {
    Scan(Report),
    Review(Proposal),
}
pub struct Panel {
    pub external: bool,
    pub step: Step,
    pub report: Report,
    pub page: usize,
    pub pages: usize,
    pub filter: String,
    pub selected: BTreeSet<String>,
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
    pub fn select(&mut self, index: usize) -> Result<()> {
        ensure!(self.step == Step::Files, "Not selecting files");
        let path = &self.report.sources.get(index).context("Source list changed")?.path;
        if !self.selected.remove(path) {
            ensure!(self.selected.len() < 8, tr("每次最多选择 8 份文件", "Select up to 8 files"));
            self.selected.insert(path.clone());
        }
        Ok(())
    }
    pub fn prepare(&mut self, brief: String) -> Result<()> {
        if inspection(&brief) {
            self.go(Step::Overview);
            return Ok(());
        }
        self.request = Some(Request::prepare(&self.base, &self.selected, brief)?);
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
            selected: BTreeSet::new(),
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
            Step::Files => p.go(Step::Overview),
            Step::Consent => {
                p.request = None;
                p.go(Step::Files)
            }
            Step::Review => {
                p.request = None;
                p.proposal = None;
                p.go(Step::Files)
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
            Step::Overview => p.go(Step::Files),
            Step::Files => {
                ensure!(!p.selected.is_empty(), tr("先选择要修改的文件", "Choose files to edit"));
                if let Some(brief) = platform::ask(tr(
                    "填写开发需求，下一步核对文件后再发送",
                    "Describe a change. Review the files before sending.",
                ))? {
                    p.prepare(brief)?;
                }
            }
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
    pub fn existing_key(&mut self, key: &Key) -> Result<()> {
        match key {
            Key::Named(NamedKey::Escape) => self.existing_back()?,
            Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => self.existing_panel()?.next_page(-1),
            Key::Named(NamedKey::ArrowRight | NamedKey::PageDown) => self.existing_panel()?.next_page(1),
            _ => (),
        }
        Ok(())
    }
}
