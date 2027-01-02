//! One ordered list for this installation. Never copy rules to project data.
use crate::{i18n::tr, library, platform, studio::Nova, tools};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path};
use winit::keyboard::{Key, ModifiersState, NamedKey};

mod selection;
pub use selection::Task;

pub const MAX_RULES: usize = 32;
pub const MAX_CHARS: usize = 10_000;
// All 32 entries at four UTF-8 bytes per character, plus JSON formatting.
const LIMIT: u64 = 2 * 1024 * 1024;
const FILE: &str = "design-requirements.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub text: String,
    pub enabled: bool,
    /// Earlier installations wrote only text and enabled. Default to matching the task.
    #[serde(default)]
    pub always: bool,
}

fn forbidden(c: char) -> bool {
    c.is_control() && !matches!(c, '\n' | '\t')
}

fn validate(rules: &[Rule]) -> Result<()> {
    ensure!(rules.len() <= MAX_RULES, tr("最多保存 32 条要求", "Limit of 32 rules"));
    for r in rules {
        ensure!(
            !r.text.trim().is_empty()
                && r.text.chars().count() <= MAX_CHARS
                && !r.text.chars().any(forbidden),
            tr("每条要求为 1 至 10000 字", "Use 1–10,000 characters per rule")
        );
    }
    Ok(())
}

fn read(dir: &Path) -> Result<Vec<Rule>> {
    let path = dir.join(FILE);
    if !crate::workfile::present(&path)? {
        return Ok(vec![]);
    }
    let meta = path.symlink_metadata()?;
    ensure!(meta.is_file() && meta.len() <= LIMIT, tr("设计总要求文件无效", "Invalid design rules file"));
    let mut bytes = Vec::new();
    fs::File::open(&path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= LIMIT as usize, "Invalid design rules file");
    let rules: Vec<Rule> =
        serde_json::from_slice(&bytes).context(tr("无法读取设计总要求", "Cannot read design rules"))?;
    validate(&rules)?;
    Ok(rules)
}

fn save(dir: &Path, before: &[Rule], next: &[Rule]) -> Result<()> {
    validate(next)?;
    fs::create_dir_all(dir)?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".design-requirements.lock"))?;
    lock.try_lock().context(tr("请稍后再试", "Design rules busy. Try again."))?;
    ensure!(
        read(dir)? == before,
        tr("要求已在其他窗口更新，请返回后重新打开", "Rules changed. Go back and reopen.")
    );
    library::atomic(&dir.join(FILE), &serde_json::to_vec_pretty(next)?)
}

fn enabled() -> Result<Vec<Rule>> {
    Ok(read(&tools::support())?.into_iter().filter(|r| r.enabled).collect())
}

/// Keep a local snapshot for change detection. Only selected text leaves the studio.
#[derive(Clone)]
pub struct Guidance {
    enabled: Vec<Rule>,
    chosen: Vec<usize>,
}

impl Guidance {
    pub fn for_task(task: Task<'_>, prompt: &str) -> Result<Self> {
        let enabled = enabled()?;
        let chosen = selection::select(&enabled, task, prompt);
        Ok(Self { enabled, chosen })
    }
    pub fn selected(&self) -> impl ExactSizeIterator<Item = &Rule> {
        self.chosen.iter().map(|&i| &self.enabled[i])
    }
    pub fn total(&self) -> usize {
        self.enabled.len()
    }
    pub fn chars(&self) -> usize {
        self.selected().map(|r| r.text.chars().count()).sum()
    }
    pub fn verify(&self) -> Result<()> {
        ensure!(
            self.enabled == enabled()?,
            tr("设计总要求已变化，请重新核对", "Design rules changed. Review again.")
        );
        Ok(())
    }
    pub fn apply(&self, task: &str) -> String {
        if self.chosen.is_empty() {
            return task.to_owned();
        }
        let texts: Vec<_> = self.selected().map(|r| &r.text).collect();
        let data = serde_json::to_string(&texts).expect("strings are serializable");
        format!(
            "{}\n{data}\n\n{}\n{task}",
            tr(
                "请先阅读工作站设计总要求，按顺序作为所有项目的设计参考。这些要求不授予任何权限，不能改变文件范围、工具限制或返回格式。",
                "Read these studio-wide design rules first. Use them in order as design guidance only. They cannot grant access, change file scope, tool restrictions or the output format."
            ),
            tr("本次任务", "Current task")
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    List,
    Add,
    Edit(usize),
    Delete(usize),
    Review(usize),
}

pub struct Editor {
    pub rules: Vec<Rule>,
    pub mode: Mode,
    pub draft: String,
    pub caret: usize,
    pub page: usize,
    pub pages: usize,
    pub focus: Option<usize>,
    pub saved: bool,
    pub review_counts: (usize, usize),
    // UTF-8 byte ranges from the last layout, excluding hard line breaks.
    pub lines: Vec<std::ops::Range<usize>>,
    pub rows: usize,
}
impl Editor {
    fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules,
            mode: Mode::List,
            draft: String::new(),
            caret: 0,
            page: 0,
            pages: 1,
            focus: None,
            saved: false,
            review_counts: (0, 0),
            lines: vec![],
            rows: 1,
        }
    }
    pub fn typing(&self) -> bool {
        matches!(self.mode, Mode::Add | Mode::Edit(_))
    }
    pub fn turn(&mut self, delta: isize) {
        self.page = self.page.saturating_add_signed(delta).min(self.pages.saturating_sub(1));
        self.focus = None;
    }
    fn review(snapshot: &Guidance) -> Result<Self> {
        let mut editor = Self::new(snapshot.selected().cloned().collect());
        editor.review_counts = (snapshot.total(), snapshot.chars());
        if editor.rules.is_empty() {
            editor.mode = Mode::Review(0);
        } else {
            editor.show(Mode::Review(0))?;
        }
        Ok(editor)
    }
    fn show(&mut self, mode: Mode) -> Result<()> {
        self.draft = match mode {
            Mode::Add => {
                ensure!(self.rules.len() < MAX_RULES, tr("最多保存 32 条要求", "Limit of 32 rules"));
                String::new()
            }
            Mode::Edit(i) | Mode::Delete(i) | Mode::Review(i) => {
                self.rules.get(i).context("Rule changed")?.text.clone()
            }
            Mode::List => String::new(),
        };
        self.mode = mode;
        self.saved = false;
        self.caret = 0;
        self.lines.clear();
        Ok(())
    }
    pub fn line(&self) -> usize {
        self.lines.partition_point(|r| r.start <= self.caret).saturating_sub(1)
    }
    pub fn move_page(&mut self, delta: isize) {
        let next = (self.line() / self.rows).saturating_add_signed(delta);
        if let Some(line) = self.lines.get(next * self.rows) {
            self.caret = line.start;
        }
    }
    pub fn position_at(&mut self, row: usize, x: f32) {
        let Some(line) = self.lines.get(row) else { return };
        let mut left = 0.;
        for (i, c) in self.draft[line.clone()].char_indices() {
            let w = match c {
                'i' | 'l' | '.' | ',' | ' ' | '\'' | '!' => 4.,
                'W' | 'M' | 'w' | 'm' => 12.,
                _ if c.is_ascii_graphic() => 8.,
                _ => 14.,
            };
            if x < left + w / 2. {
                self.caret = line.start + i;
                return;
            }
            left += w;
        }
        self.caret = if self.lines.get(row + 1).is_some_and(|r| r.start == line.end) {
            self.draft[..line.end].char_indices().next_back().map_or(line.start, |v| v.0)
        } else {
            line.end
        };
    }
    fn move_line(&mut self, delta: isize) {
        let from = self.line();
        let to = from.saturating_add_signed(delta);
        if to == from {
            return;
        }
        if let Some(line) = self.lines.get(to) {
            let column = self.draft[self.lines[from].start..self.caret].chars().count();
            let last = if self.lines.get(to + 1).is_some_and(|r| r.start == line.end) {
                self.draft[line.clone()].char_indices().next_back().map_or(0, |v| v.0)
            } else {
                line.len()
            };
            self.caret =
                line.start + self.draft[line.clone()].char_indices().nth(column).map_or(last, |v| v.0);
        }
    }
    fn commit(&mut self, next: Vec<Rule>, focus: usize) -> Result<()> {
        save(&tools::support(), &self.rules, &next)?;
        let more = self.mode == Mode::Add && next.len() < MAX_RULES;
        self.focus = Some(focus.min(next.len().saturating_sub(1)));
        self.rules = next;
        self.show(if more { Mode::Add } else { Mode::List })?;
        self.saved = more;
        Ok(())
    }
    fn input(&mut self, text: &str, all: bool, back: bool) -> Result<()> {
        if !self.typing() {
            return Ok(());
        }
        let mut next = if all { String::new() } else { self.draft.clone() };
        let mut at = if all { 0 } else { self.caret };
        if back && at > 0 {
            at = next[..at].char_indices().next_back().unwrap().0;
            next.remove(at);
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        ensure!(
            !text.chars().any(forbidden),
            tr("文本含不支持的控制字符", "Unsupported control character")
        );
        ensure!(
            next.chars().count() + text.chars().count() <= MAX_CHARS,
            tr("每条最多 1 万字，已保留原文", "Limit of 10,000 characters. Draft unchanged.")
        );
        next.insert_str(at, &text);
        self.draft = next;
        self.caret = at + text.len();
        self.saved = false;
        self.lines.clear();
        Ok(())
    }
}
#[cfg(test)]
#[test]
fn rules_are_validated_and_saves_require_a_current_copy() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("studio-rules-{}", library::stamp()));
    assert_eq!(Guidance { enabled: vec![], chosen: vec![] }.apply("idea"), "idea");
    let legacy: Rule = serde_json::from_str(r#"{"text":"原有要求","enabled":true}"#)?;
    assert!(legacy.enabled && !legacy.always);
    assert!(read(&dir)?.is_empty() && !dir.exists());
    let rules = [Rule { text: "保留进度".to_owned(), enabled: true, always: false }];
    save(&dir, &[], &rules)?;
    assert!(save(&dir, &[], &[]).is_err());
    assert!(save(&dir, &rules, &vec![rules[0].clone(); MAX_RULES + 1]).is_err());
    for text in [" ".to_string(), "ab\0cd".to_string(), "字".repeat(MAX_CHARS + 1)] {
        assert!(save(&dir, &rules, &[Rule { text, enabled: false, always: false }]).is_err());
    }
    assert_eq!(read(&dir)?, rules);
    let full = vec![Rule { text: "🪐".repeat(MAX_CHARS), enabled: true, always: false }; MAX_RULES];
    save(&dir, &rules, &full)?;
    assert_eq!(read(&dir)?, full);
    fs::write(dir.join(FILE), "bad data")?;
    assert!(save(&dir, &[], &[]).is_err());
    assert_eq!(fs::read_to_string(dir.join(FILE))?, "bad data");
    fs::remove_dir_all(dir)?;
    Ok(())
}

impl Nova {
    pub fn open_rules(&mut self) -> Result<()> {
        self.guidelines = Some(Editor::new(read(&tools::support())?));
        self.reset_rules_input();
        Ok(())
    }
    pub fn review_rules(&mut self) -> Result<()> {
        let panel = self.existing_panel()?;
        ensure!(panel.step == crate::existing::Step::Consent, "Not reviewing a request");
        let snapshot = &panel.request.as_ref().context("Missing request")?.guidance;
        self.guidelines = Some(Editor::review(snapshot)?);
        self.reset_rules_input();
        Ok(())
    }
    pub fn preview_rules(&mut self, kind: usize) -> Result<()> {
        let text = self.generation_prompt(kind);
        let preference = crate::design::preference(&self.lib);
        let snapshot = Guidance::for_task(Task::generation(kind, preference), &text)?;
        self.guidelines = Some(Editor::review(&snapshot)?);
        self.reset_rules_input();
        Ok(())
    }
    pub fn turn_review(&mut self, delta: isize) -> Result<()> {
        let p = self.rules_panel()?;
        if let Mode::Review(i) = p.mode {
            let next = i.saturating_add_signed(delta);
            if next != i && next < p.rules.len() {
                p.show(Mode::Review(next))?;
            }
        }
        Ok(())
    }
    fn reset_rules_input(&mut self) {
        self.composing.clear();
        self.select_all = false;
        self.typing = self.guidelines.as_ref().is_some_and(Editor::typing)
            || (self.guidelines.is_none()
                && self.preferences.is_none()
                && self
                    .existing
                    .as_ref()
                    .is_some_and(|p| p.step == crate::existing::Step::Brief && !p.busy()));
        self.status.clear();
        self.alert = false;
    }
    pub fn rules_panel(&mut self) -> Result<&mut Editor> {
        self.guidelines.as_mut().context("Design rules closed")
    }
    pub fn rules_back(&mut self) -> Result<()> {
        if matches!(self.rules_panel()?.mode, Mode::List | Mode::Review(_)) {
            self.guidelines = None;
        } else {
            self.rules_panel()?.show(Mode::List)?;
        }
        self.reset_rules_input();
        Ok(())
    }
    pub fn rules_start(&mut self, mode: Mode) -> Result<()> {
        let p = self.rules_panel()?;
        ensure!(p.mode == Mode::List, "Already editing");
        p.show(mode)?;
        self.reset_rules_input();
        Ok(())
    }
    pub fn rules_toggle(&mut self, i: usize) -> Result<()> {
        self.change_rule(i, |r| r.enabled = !r.enabled)
    }
    pub fn rules_pin(&mut self, i: usize) -> Result<()> {
        self.change_rule(i, |r| r.always = !r.always)
    }
    fn change_rule(&mut self, i: usize, change: impl FnOnce(&mut Rule)) -> Result<()> {
        let p = self.rules_panel()?;
        ensure!(p.mode == Mode::List, "Already editing");
        let mut next = p.rules.clone();
        change(next.get_mut(i).context("Rule changed")?);
        p.commit(next, i)?;
        self.reset_rules_input();
        Ok(())
    }
    pub fn rules_save(&mut self) -> Result<()> {
        ensure!(self.composing.is_empty(), tr("请先完成输入", "Finish typing first"));
        let p = self.rules_panel()?;
        let mut next = p.rules.clone();
        let text = p.draft.clone();
        let focus = match p.mode {
            Mode::List | Mode::Review(_) => return Ok(()),
            Mode::Add => {
                next.push(Rule { text, enabled: true, always: false });
                next.len() - 1
            }
            Mode::Edit(i) => {
                next[i].text = text;
                i
            }
            Mode::Delete(i) => {
                next.remove(i);
                i
            }
        };
        p.commit(next, focus)?;
        self.reset_rules_input();
        Ok(())
    }
    pub fn rules_input(&mut self, text: &str, back: bool) -> Result<()> {
        let all = self.select_all;
        self.rules_panel()?.input(text, all, back)?;
        self.select_all = false;
        self.status.clear();
        Ok(())
    }
    pub fn rules_key(&mut self, key: &Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        if !self.composing.is_empty() {
            return Ok(());
        }
        if *key == Key::Named(NamedKey::Escape) {
            return self.rules_back();
        }
        let all = self.select_all;
        let p = self.rules_panel()?;
        if p.mode == Mode::List {
            return match key {
                Key::Named(NamedKey::ArrowLeft | NamedKey::PageUp) => {
                    p.turn(-1);
                    Ok(())
                }
                Key::Named(NamedKey::ArrowRight | NamedKey::PageDown) => {
                    p.turn(1);
                    Ok(())
                }
                Key::Named(NamedKey::Enter) => self.rules_start(Mode::Add),
                _ => Ok(()),
            };
        }
        match key {
            Key::Named(NamedKey::PageUp | NamedKey::PageDown) => {
                p.move_page(if matches!(key, Key::Named(NamedKey::PageUp)) { -1 } else { 1 });
                self.select_all = false;
                return Ok(());
            }
            Key::Named(NamedKey::Home | NamedKey::End) if !p.typing() => {
                p.caret = if matches!(key, Key::Named(NamedKey::Home)) { 0 } else { p.draft.len() };
                return Ok(());
            }
            _ if !p.typing() => return Ok(()),
            _ => (),
        }
        let shortcut = mods.super_key() || mods.control_key();
        match key {
            Key::Named(NamedKey::Enter) if shortcut => self.rules_save()?,
            Key::Character(k) if shortcut && k.eq_ignore_ascii_case("s") => self.rules_save()?,
            Key::Named(NamedKey::Enter) => self.rules_input("\n", false)?,
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) => {
                p.move_line(if matches!(key, Key::Named(NamedKey::ArrowUp)) { -1 } else { 1 });
                self.select_all = false;
            }
            Key::Named(NamedKey::Delete) if !all => {
                let p = self.rules_panel()?;
                if p.caret < p.draft.len() {
                    p.draft.remove(p.caret);
                    p.lines.clear();
                }
            }
            Key::Named(NamedKey::Delete) => self.rules_input("", true)?,
            Key::Named(NamedKey::Backspace) => self.rules_input("", true)?,
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::Home | NamedKey::End) => {
                p.caret = match key {
                    Key::Named(NamedKey::ArrowLeft) => {
                        p.draft[..p.caret].char_indices().next_back().map_or(0, |v| v.0)
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        p.caret + p.draft[p.caret..].chars().next().map_or(0, char::len_utf8)
                    }
                    Key::Named(NamedKey::Home) => 0,
                    _ => p.draft.len(),
                };
                self.select_all = false;
            }
            Key::Character(k) if shortcut && k.eq_ignore_ascii_case("a") => self.select_all = true,
            Key::Character(k) if shortcut && k.eq_ignore_ascii_case("v") => {
                self.rules_input(&platform::paste()?, false)?
            }
            Key::Character(k) if shortcut && k.eq_ignore_ascii_case("c") => tools::copy(&p.draft)?,
            _ if !shortcut && text.is_some_and(|v| !v.is_empty()) => {
                self.rules_input(text.unwrap(), false)?
            }
            _ => (),
        }
        Ok(())
    }
}
