//! Build interactions run outside the frame and input handlers.
use super::*;
use crate::workfile::build_center::{self as service, Build, History, Preflight, Target};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Refresh,
    Export,
    Verify,
    Locate,
}
enum Reply {
    Loaded(Box<Result<Preflight>>, Result<History>),
    Published(Box<Build>),
    Verified(PathBuf),
}
#[derive(Default)]
pub struct Panel {
    pub report: Option<Preflight>,
    pub history: History,
    pub records: bool,
    pub detail: bool,
    pub size: usize,
    pub platform: usize,
    pub previous: usize,
    pub verified: Option<PathBuf>,
    pub problem: Option<String>,
    pub current: Option<Job>,
    pending: Option<mpsc::Receiver<Result<Reply>>>,
}
impl Panel {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn target(&self) -> Option<&Target> {
        self.report.as_ref()?.targets.get(self.platform)
    }
    pub fn record(&self) -> Option<&Build> {
        self.history.items.get(self.previous)
    }
    pub fn len(&self) -> usize {
        if self.records {
            self.history.items.len()
        } else {
            self.report.as_ref().map_or(0, |r| r.targets.len())
        }
    }
    pub fn selected(&self) -> usize {
        if self.records { self.previous } else { self.platform }
    }
    pub fn choose(&mut self, i: usize, detail: bool) {
        if self.busy() {
            return;
        }
        let i = i.min(self.len().saturating_sub(1));
        if i != self.selected() && self.report.is_some() {
            self.problem = None;
        }
        if self.records {
            if self.previous != i {
                self.verified = None;
            }
            self.previous = i;
        } else {
            self.platform = i;
        }
        self.detail = detail;
    }
    pub fn wait_on_close(&mut self) -> Result<()> {
        if let Some(rx) = self.pending.take() {
            rx.recv()??;
        }
        Ok(())
    }
    pub fn copy_report(&self) -> Result<()> {
        let text = serde_json::to_string_pretty(&serde_json::json!({
            "preflight": self.report,
            "records":self.history,
            "message":self.problem,
            "verified":self.verified
        }))?;
        crate::tools::copy(&text)
    }
}

impl Nova {
    pub fn builds(&self) -> Option<&Panel> {
        self.workspace.as_ref()?.builds.as_ref()
    }
    pub fn builds_mut(&mut self) -> Result<&mut Panel> {
        self.workspace()?.builds.as_mut().context("Open the build center first")
    }
    pub fn show_builds(&mut self) -> Result<()> {
        self.check_workspace()?;
        ensure!(
            self.busy.is_none() && !self.workspace()?.scanning(),
            tr("请等待索引结束", "Wait for indexing to finish")
        );
        self.workspace()?.builds = Some(Panel::default());
        self.build_job(Job::Refresh)
    }
    pub fn hide_builds(&mut self) -> Result<()> {
        if self.builds_mut()?.busy() {
            return Ok(());
        }
        self.workspace()?.builds = None;
        self.show_workspace()
    }
    pub fn build_job(&mut self, job: Job) -> Result<()> {
        let panel = self.builds().context("Build center")?;
        if panel.busy() {
            return Ok(());
        }
        self.check_workspace()?;
        let target = panel.target().filter(|t| t.ready).map(|t| t.target);
        let revision = panel.report.as_ref().map(|r| r.revision.clone());
        let record = panel.record().cloned();
        let lib = self.lib.clone();
        let (tx, rx) = mpsc::channel();
        self.typing = false;
        self.composing.clear();
        self.status.clear();
        let panel = self.builds_mut()?;
        panel.problem = None;
        panel.verified = None;
        panel.pending = Some(rx);
        panel.current = Some(job);
        std::thread::spawn(crate::i18n::inherit(move || {
            let go = || -> Result<Reply> {
                Ok(match job {
                    Job::Refresh => {
                        Reply::Loaded(Box::new(service::preflight(&lib)), service::history(&lib))
                    }
                    Job::Export => {
                        let options = service::Options {
                            expected_revision: Some(
                                revision.as_deref().context("Missing build preflight")?,
                            ),
                            project_id: lib.project_id(),
                            ..Default::default()
                        };
                        let info =
                            service::export(&lib, target.context("Check the build target")?, options)?;
                        Reply::Published(Box::new(serde_json::from_value(info["build"].clone())?))
                    }
                    Job::Verify | Job::Locate => {
                        let record = record.context("Select a build")?;
                        let path = service::verify(&lib, &record.id, Some(&record))?;
                        if job == Job::Locate {
                            crate::platform::reveal(&path)?;
                        }
                        Reply::Verified(path)
                    }
                })
            };
            let _ = tx.send(go());
        }));
        Ok(())
    }
    pub(super) fn poll_builds(&mut self) -> Result<bool> {
        let panel = self.builds_mut()?;
        let Some(rx) = &panel.pending else { return Ok(false) };
        let reply = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(_) => Err(anyhow::anyhow!("Build worker stopped")),
        };
        panel.pending = None;
        panel.current = None;
        match reply {
            Ok(Reply::Loaded(report, history)) => {
                let selected = panel.target().map(|t| t.target);
                let record = panel.record().map(|r| r.id.clone());
                panel.report = match *report {
                    Ok(data) => Some(data),
                    Err(e) => {
                        panel.problem = Some(format!("{e:#}"));
                        None
                    }
                };
                panel.history = match history {
                    Ok(data) => data,
                    Err(e) => {
                        panel.problem = Some(format!("{e:#}"));
                        History::default()
                    }
                };
                panel.platform = panel
                    .report
                    .as_ref()
                    .and_then(|r| r.targets.iter().position(|t| Some(t.target) == selected))
                    .unwrap_or(0);
                panel.previous =
                    panel.history.items.iter().position(|r| Some(&r.id) == record.as_ref()).unwrap_or(0);
            }
            Ok(Reply::Published(record)) => {
                panel.history.items.insert(0, *record);
                panel.previous = 0;
                panel.records = true;
                panel.detail = true;
                self.note(tr("打包成功，已保留独立副本", "Build complete. A separate copy is ready."));
            }
            Ok(Reply::Verified(path)) => {
                panel.verified = Some(path);
                self.note(tr("产物大小和 SHA-256 均匹配", "Output size and SHA-256 match"));
            }
            Err(e) => panel.problem = Some(format!("{e:#}").replace(['\n', '\r'], " ")),
        }
        Ok(true)
    }
    pub(super) fn builds_key(&mut self, key: &Key, mods: ModifiersState) -> Result<()> {
        let p = self.builds_mut()?;
        if p.busy() {
            return Ok(());
        }
        let shortcut = mods.super_key() || mods.control_key();
        match key {
            Key::Named(NamedKey::Escape) => self.hide_builds()?,
            Key::Character(s) if shortcut && s.eq_ignore_ascii_case("r") => self.build_job(Job::Refresh)?,
            Key::Named(NamedKey::Tab) => {
                p.records = !p.records;
                p.detail = false;
            }
            Key::Named(NamedKey::ArrowLeft) => p.detail = false,
            Key::Named(NamedKey::ArrowRight | NamedKey::Enter) => p.detail = true,
            Key::Named(k) => {
                let step = match k {
                    NamedKey::ArrowDown => 1,
                    NamedKey::ArrowUp => -1,
                    NamedKey::PageUp => -(p.size as isize),
                    NamedKey::PageDown => p.size as isize,
                    _ => return Ok(()),
                };
                p.choose(p.selected().saturating_add_signed(step), p.detail);
            }
            _ => (),
        }
        Ok(())
    }
}
