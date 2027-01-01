//! Proposal requests run on a worker, separate from editor tool dispatch.
use super::*;
use crate::workfile::proposals::{self, Item, Queue, Review};
mod reader;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Read,
    Accept,
    Reject,
    Compose,
}
#[derive(Default)]
pub struct Inbox {
    pub reader: Option<reader::Reader>,
    pub queue: Queue,
    pub selected: usize,
    pub per_page: usize,
    pub review: Option<Review>,
    pub field: usize,
    pub page_size: usize,
    pub details: bool,
    pub mode: Mode,
    pub pack: Option<String>,
    pub pack_revision: Option<String>,
    pub route: crate::routing::Route,
    pub prompt: String,
    pub error: Option<String>,
    pending: Option<mpsc::Receiver<Result<Reply>>>,
}
enum Reply {
    Loaded(Queue, usize, Result<Option<Review>>),
    Applied(usize),
}
pub enum Request {
    Load,
    Select(usize),
    Draft,
    Generate,
    Decide,
}
impl Inbox {
    pub fn current(&self) -> Option<&Item> {
        self.queue.items.get(self.selected)
    }
    pub fn count(&self) -> usize {
        self.review.as_ref().map_or(0, |d| d.fields.len())
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn wait_on_close(&mut self) -> Result<()> {
        if let Some(rx) = self.pending.take() {
            rx.recv()??;
        }
        Ok(())
    }
}
impl Nova {
    pub fn inbox(&self) -> Option<&Inbox> {
        self.workspace.as_ref()?.inbox.as_ref()
    }
    pub fn inbox_mut(&mut self) -> Result<&mut Inbox> {
        self.workspace()?.inbox.as_mut().context("Open proposals first")
    }
    pub fn show_proposals(&mut self) -> Result<()> {
        self.check_workspace()?;
        ensure!(
            self.busy.is_none() && !self.workspace()?.scanning(),
            tr("正在读取工程，请稍候", "Wait for indexing to finish")
        );
        let ws = self.workspace()?;
        let pack = ws.current().filter(|f| f.kind == Kind::Content).map(|f| f.path.clone());
        let pack_revision = ws.current().map(|f| f.revision.clone());
        ws.inbox = Some(Inbox { pack, pack_revision, ..Default::default() });
        self.proposal_request(Request::Load)
    }
    pub fn proposal_back(&mut self) -> Result<()> {
        let p = self.inbox_mut()?;
        if p.busy() {
            return Ok(());
        }
        if p.reader.take().is_some() {
            return Ok(());
        }
        if p.mode != Mode::Read {
            p.mode = Mode::Read;
        } else {
            self.workspace()?.inbox = None;
            self.show_workspace()?;
        }
        self.typing = false;
        self.composing.clear();
        Ok(())
    }
    pub fn proposal_request(&mut self, request: Request) -> Result<()> {
        self.check_workspace()?;
        let p = self.inbox().context("Open proposals first")?;
        if p.busy() {
            return Ok(());
        }
        if matches!(request, Request::Generate) {
            ensure!(
                p.reader.as_ref().is_some_and(|r| r.sending && r.page + 1 == r.count()),
                tr("请先核对所有接收工具", "Review all recipient tools first")
            );
        }
        let lib = self.lib.clone();
        let route = p.route.clone();
        let pack_revision = p.pack_revision.clone();
        let mode = p.mode;
        let prompt = p.prompt.clone();
        let pack = p.pack.clone();
        let revision = p.review.as_ref().map(|v| (v.id.clone(), v.expected_revision.clone()));
        let selected = if let Request::Select(i) = request {
            p.queue.items.get(i).context("No such proposal")?.id.clone()
        } else {
            p.current().map(|v| v.id.clone()).unwrap_or_default()
        };
        let (tx, rx) = mpsc::channel();
        self.typing = false;
        self.composing.clear();
        self.status.clear();
        let p = self.inbox_mut()?;
        p.error = None;
        p.reader = None;
        p.pending = Some(rx);
        if matches!(request, Request::Draft | Request::Generate | Request::Select(_)) {
            p.details = true;
        }
        std::thread::spawn(crate::i18n::inherit(move || {
            let run = || -> Result<Reply> {
                let id = match request {
                    Request::Load | Request::Select(_) => selected,
                    Request::Draft => proposals::propose_draft(&lib, None)?.id,
                    Request::Generate => {
                        ensure!(mode == Mode::Compose, "Open the request form first");
                        proposals::generate(
                            &lib,
                            route,
                            pack_revision.as_deref(),
                            &pack.context("Select a content pack")?,
                            &prompt,
                        )?
                        .id
                    }
                    Request::Decide if mode == Mode::Reject => {
                        proposals::reject(&lib, &selected)?;
                        String::new()
                    }
                    Request::Decide if mode == Mode::Accept => {
                        let (id, expected) = revision.context("Review changes first")?;
                        ensure!(id == selected, "Review changes first");
                        return Ok(Reply::Applied(proposals::accept(&lib, &id, &expected)?.changed));
                    }
                    Request::Decide => anyhow::bail!("Confirm your choice first"),
                };
                let queue = proposals::list(&lib)?;
                let index = queue.items.iter().position(|item| item.id == id).unwrap_or(0);
                let review =
                    queue.items.get(index).map(|item| proposals::review(&lib, &item.id)).transpose();
                Ok(Reply::Loaded(queue, index, review))
            };
            let _ = tx.send(run());
        }));
        Ok(())
    }
    pub(super) fn poll_inbox(&mut self) -> Result<bool> {
        let p = self.inbox_mut()?;
        let Some(rx) = &p.pending else { return Ok(false) };
        let reply = match rx.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(_) => Err(anyhow::anyhow!("Proposal worker stopped")),
        };
        p.pending = None;
        p.field = 0;
        match reply {
            Ok(Reply::Applied(count)) => {
                self.reload_workspace()?;
                self.note(tr_format!(
                    "已采用提案，修改 {count} 个文件 · 可在历史中恢复",
                    "Applied to {count} files · Undo in History"
                ));
            }
            Ok(Reply::Loaded(queue, index, review)) => {
                if p.mode == Mode::Compose {
                    p.prompt.clear();
                }
                if queue.items.is_empty() {
                    p.details = false;
                }
                p.mode = Mode::Read;
                p.queue = queue;
                p.selected = index;
                p.review = match review {
                    Ok(v) => v,
                    Err(e) => {
                        p.error = Some(format!("{e:#}"));
                        None
                    }
                };
            }
            Err(e) => {
                if p.mode != Mode::Compose {
                    p.mode = Mode::Read;
                    p.review = None;
                }
                p.error = Some(format!("{e:#}"));
            }
        }
        Ok(true)
    }
    pub(super) fn inbox_key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        let shortcut = mods.super_key() || mods.control_key();
        let p = self.inbox().context("Open proposals first")?;
        if p.busy() || !self.composing.is_empty() {
            return Ok(());
        }
        if p.reader.is_some() {
            match key {
                Key::Named(NamedKey::Escape) => return self.proposal_back(),
                Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => {
                    self.inbox_mut()?.reader.as_mut().unwrap().turn(false)
                }
                Key::Named(NamedKey::ArrowRight | NamedKey::PageDown) => {
                    self.inbox_mut()?.reader.as_mut().unwrap().turn(true)
                }
                _ => (),
            }
            return Ok(());
        }
        if self.typing && p.mode == Mode::Compose {
            match key {
                Key::Named(NamedKey::Backspace) => {
                    if self.select_all {
                        self.inbox_mut()?.prompt.clear();
                        self.select_all = false;
                    } else {
                        self.inbox_mut()?.prompt.pop();
                    }
                }
                Key::Named(NamedKey::Enter | NamedKey::Escape) => self.typing = false,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("a") => self.select_all = true,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("v") => {
                    self.workspace_type(&crate::platform::paste()?)
                }
                _ if !shortcut => self.workspace_type(text.unwrap_or("")),
                _ => (),
            }
        } else if *key == Key::Named(NamedKey::Escape) {
            self.proposal_back()?;
        } else if p.mode == Mode::Read {
            match key {
                Key::Named(NamedKey::ArrowLeft) => self.inbox_mut()?.details = false,
                Key::Named(NamedKey::ArrowRight) => self.inbox_mut()?.details = true,
                Key::Character(s) if shortcut && s.eq_ignore_ascii_case("r") => {
                    self.proposal_request(Request::Load)?
                }
                Key::Named(k) => {
                    let (size, count, i) = if p.details {
                        (p.page_size, p.count(), p.field)
                    } else {
                        (p.per_page, p.queue.items.len(), p.selected)
                    };
                    let d = match k {
                        NamedKey::ArrowUp => -1,
                        NamedKey::ArrowDown => 1,
                        NamedKey::PageUp => -(size as isize),
                        NamedKey::PageDown => size as isize,
                        _ => return Ok(()),
                    };
                    let row = i.saturating_add_signed(d).min(count.saturating_sub(1));
                    if p.details {
                        self.inbox_mut()?.field = row;
                    } else if count > 0 {
                        self.proposal_request(Request::Select(row))?;
                        self.inbox_mut()?.details = false;
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }
}
