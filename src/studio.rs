use crate::i18n::tr;
use crate::{
    art::{Camera, Media, scene},
    library::{Entry, Library, change_part},
    tools::{self, Settings},
};
use anyhow::{Context, Result, ensure};
use jian_ui::{Point2D, Rect};
use op_editor_core::model3d::{Model3d, Part, Solid};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, mpsc},
    time::Instant,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Tool(usize),
    Actor(bool),
    Background,
    Acp,
    Model(usize),
    Part,
    Add,
    Settings,
    Language,
    Updates,
    View,
    Project,
    Cli,
    Mcp,
    Developer,
    Package,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preferences {
    General,
    Tools,
    Releases,
}

pub struct Nova {
    pub preferences: Option<Preferences>,
    pub guidelines: Option<crate::guidelines::Editor>,
    pub existing: Option<crate::existing::Panel>,
    pub external_game: bool,
    pub center: Option<crate::center::Center>,
    pub workspace: Option<crate::workspace::Workspace>,
    pub track_recent: bool,
    pub opened_directory: String,
    pub lib: Library,
    pub default_project: bool,
    pub updater: crate::update::Updater,
    pub design: crate::design::Design,
    pub session: Option<crate::play::Session>,
    pub return_mode: Option<usize>,
    pub task_index: Option<usize>,
    pub bound: std::collections::BTreeMap<String, String>,
    pub lab: crate::battle::Lab,
    pub replay: Option<crate::demo::Replay>,
    pub arena: Option<crate::survival::Arena>,
    pub player_only: bool,
    pub entries: Vec<Entry>,
    pub cache: HashMap<String, Media>,
    pub current: String,
    pub active: usize,
    pub camera: Camera,
    pub filter: usize,
    pub mode: usize,
    pub page: usize,
    pub page_size: usize,
    pub prompt: String,
    pub select_all: bool,
    pub composing: String,
    pub typing: bool,
    pub reference: bool,
    pub settings: Settings,
    pub panel: crate::dispatch_panel::Panel,
    pub batch_running: bool,
    pub discovery: crate::discovery::Discovery,
    pub menu: Option<Menu>,
    pub build_menu: Vec<crate::package::Action>,
    pub menu_anchor: Option<Rect>,
    pub immersive: bool,
    pub controls_visible: bool,
    pub last_input: Instant,
    pub title_inset: f32,
    pub offset: usize,
    pub status: String,
    pub alert: bool,
    pub busy: Option<(mpsc::Receiver<Result<Value>>, Instant)>,
    pub(crate) build_pending: bool,
    pub transform: usize,
    pub drag: Option<(Point2D, Camera, Rect)>,
    pub history: Vec<Model3d>,
    pub redo: Vec<Model3d>,
    pub last_scan: Instant,
    pub last_status: Instant,
}
impl Nova {
    pub fn new(lib: Library) -> Result<Self> {
        Self::initialize(lib, false)
    }
    pub fn initialize(lib: Library, player_only: bool) -> Result<Self> {
        let mut s = Self::shell(lib, player_only)?;
        if !player_only {
            s.opened_directory = crate::workfile::directory_id(&s.lib.0)?;
            if crate::existing::scan::external(&s.lib.0) {
                s.external_game = true;
                s.inspect_game()?;
                return Ok(s);
            }
        }
        s.design = crate::design::Design::load(&s.lib)?;
        if !player_only && let Some(a) = &s.design.active {
            s.lib.bind(&s.opened_directory, &a.meta.project_id)?;
        }
        s.load_project(player_only)
    }
    pub fn landing() -> Result<Self> {
        let mut s = Self::shell(Library::at(crate::library::default_dir()), true)?;
        s.player_only = false;
        s.show_center(true)?;
        Ok(s)
    }
    fn shell(lib: Library, player_only: bool) -> Result<Self> {
        Ok(Self {
            preferences: None,
            guidelines: None,
            existing: None,
            external_game: false,
            center: None,
            workspace: None,
            track_recent: false,
            opened_directory: String::new(),
            updater: Default::default(),
            design: Default::default(),
            session: None,
            return_mode: None,
            task_index: None,
            bound: Default::default(),
            lab: Default::default(),
            replay: None,
            arena: None,
            player_only,
            default_project: lib.0 == crate::library::default_dir(),
            lib,
            entries: vec![],
            cache: HashMap::new(),
            current: String::new(),
            active: 0,
            camera: Camera::default(),
            filter: 0,
            mode: 2,
            page: 0,
            page_size: 6,
            prompt: String::new(),
            select_all: false,
            composing: String::new(),
            typing: false,
            reference: false,
            settings: if player_only { Settings::default() } else { Settings::load()? },
            panel: Default::default(),
            batch_running: false,
            discovery: Default::default(),
            menu: None,
            build_menu: vec![],
            menu_anchor: None,
            immersive: false,
            controls_visible: true,
            last_input: Instant::now(),
            title_inset: 0.,
            offset: 0,
            status: String::new(),
            alert: false,
            busy: None,
            build_pending: false,
            transform: 0,
            drag: None,
            history: vec![],
            redo: vec![],
            last_scan: Instant::now(),
            last_status: Instant::now(),
        })
    }
    fn load_project(self, player_only: bool) -> Result<Self> {
        let mut s = self;
        if player_only {
            return Ok(s);
        }
        s.scan()?;
        for name in ["Codex", "Claude Code"] {
            if crate::tools::find_bin(if name == "Codex" { "codex" } else { "claude" }).is_file()
                && !s.settings.disabled.contains(name)
            {
                s.discovery.start(name);
            }
        }

        let files = s.entries.iter().map(|e| e.file.clone()).collect::<Vec<_>>();
        for file in files {
            match s.select(file) {
                Ok(()) => break,
                Err(e) => s.report(Err(e)),
            }
        }
        s.mode = 0;
        if let Err(e) = s.refresh_preview() {
            s.report(Err(e));
        }
        Ok(s)
    }
    pub fn report(&mut self, result: Result<()>) {
        if let Err(e) = result {
            self.note(format!("{e:#}"));
            self.alert = true;
        }
    }
    pub fn note(&mut self, message: impl Into<String>) {
        self.status = message.into().replace(['\n', '\r'], " ");
        self.alert = false;
        self.last_status = Instant::now();
    }
    pub fn scan(&mut self) -> Result<bool> {
        self.last_scan = Instant::now();
        let new = self.lib.list()?;
        let settings = Settings::load()?;
        let modified = settings != self.settings;
        self.settings = settings;
        if new == self.entries {
            return Ok(modified);
        }
        let changed = self.entries.iter().find(|e| e.file == self.current)
            != new.iter().find(|e| e.file == self.current);
        self.cache.retain(|key, _| new.iter().any(|e| &e.file == key && self.entries.contains(e)));
        self.entries = new;
        if changed {
            self.history.clear();
            self.redo.clear();
            self.active = 0;
            self.menu = None;
            if !self.entries.iter().any(|e| e.file == self.current) {
                self.current = self.entries.first().map(|e| e.file.clone()).unwrap_or_default();
            }
            let key = self.current.clone();
            if !key.is_empty() {
                self.ensure_loaded(&key)?;
                if let Some(m) = self.spec() {
                    self.active = m.active;
                }
            }
        }
        Ok(true)
    }
    pub fn ensure_loaded(&mut self, file: &str) -> Result<()> {
        if !self.cache.contains_key(file) {
            let e =
                self.entries.iter().find(|e| e.file == file).context(tr("没有素材", "No asset found"))?;
            self.cache.insert(file.into(), Media::load(&self.lib, e)?);
        }
        Ok(())
    }
    pub fn select(&mut self, file: String) -> Result<()> {
        self.ensure_loaded(&file)?;
        if self.current != file {
            self.history.clear();
            self.redo.clear();
        }
        self.current = file;
        self.task_index = None;
        self.mode = if self.is_model() { 2 } else { 1 };
        self.active = self.spec().map_or(0, |m| m.active);
        self.camera = Camera::default();
        self.status.clear();
        self.reference = false;
        self.transform = 0;
        self.page =
            self.filtered().iter().position(|e| e.file == self.current).unwrap_or(0) / self.page_size;
        Ok(())
    }
    pub fn filtered(&self) -> Vec<&Entry> {
        self.entries.iter().filter(|e| self.filter == 0 || e.image == (self.filter == 1)).collect()
    }
    pub fn is_model(&self) -> bool {
        matches!(self.cache.get(&self.current), Some(Media::Model(_) | Media::Imported(_)))
    }
    pub fn spec(&self) -> Option<&Model3d> {
        if let Some(Media::Model(m)) = self.cache.get(&self.current) { Some(m) } else { None }
    }
    pub fn show_controls(&mut self) {
        self.controls_visible = true;
        self.last_input = Instant::now();
    }
    pub fn toggle_focus(&mut self) {
        self.replay = None;
        self.immersive = !self.immersive;
        self.drag = None;
        self.menu = None;
        self.typing = false;
        self.select_all = false;
        self.show_controls();
    }
    pub fn browse(&mut self, step: isize) -> Result<()> {
        let entries = self.filtered();
        if entries.is_empty() {
            return Ok(());
        }
        let i = entries.iter().position(|e| e.file == self.current);
        let next = i.map_or(0, |i| (i as isize + step).rem_euclid(entries.len() as isize) as usize);
        self.select(entries[next].file.clone())
    }
    pub fn switch_project(&mut self, lib: Library) -> Result<()> {
        let mut next = Self::new(lib)?;
        next.title_inset = self.title_inset;
        next.updater = std::mem::take(&mut self.updater);
        if self.track_recent {
            next.remember_project();
            if next.design.active.is_some() {
                next.show_workspace()?;
            }
        }
        *self = next;
        Ok(())
    }
    pub fn open_menu(&mut self, m: Menu) {
        self.menu_anchor = None;
        if m == Menu::Package {
            self.build_menu = self.build_actions();
        }
        self.show_controls();
        if let Menu::Model(_) = m
            && crate::discovery::cached(&self.panel.selected.provider).is_empty()
        {
            self.discovery.start(&self.panel.selected.provider);
        }
        self.menu = Some(m);
        self.offset = 0;
        self.typing = false;
    }
    pub fn mode(&mut self, k: usize) -> Result<()> {
        self.mode_target(k, None)
    }
    pub(crate) fn mode_target(&mut self, k: usize, target: Option<String>) -> Result<()> {
        if let Some(file) = target.as_deref() {
            self.ensure_loaded(file)?;
        }
        self.task_index = None;
        self.select_all = false;
        self.replay = None;
        self.immersive = false;
        self.typing = false;
        self.menu = None;
        if self.mode != k {
            self.design.prompts[self.mode] = std::mem::take(&mut self.prompt);
            self.prompt = std::mem::take(&mut self.design.prompts[k]);
        }
        if k == 0 {
            self.mode = 0;
            return self.refresh_preview();
        }
        if k == 3 {
            self.mode = 3;
            self.lab.load(&self.lib)?;
            self.reference = false;
            self.load_actors()?;
            return Ok(());
        }

        if let Some(file) = target {
            self.filter = 0;
            self.select(file)?;
        } else if let Some(e) = self.entries.iter().find(|e| e.image == (k == 1))
            && (self.current.is_empty() || self.is_model() != (k == 2))
        {
            self.filter = 0;
            self.select(e.file.clone())?;
        }
        self.mode = k;
        Ok(())
    }
    pub fn load_actors(&mut self) -> Result<()> {
        let mut files = self.lab.script.waves.iter().map(|e| e.model.clone()).collect::<Vec<_>>();
        files.push(self.lab.script.model.clone());
        files.extend(self.lab.script.waves.iter().map(|w| w.sprite.clone()));
        files.push(self.lab.script.sprite.clone());
        files.push(self.lab.script.background.clone());
        for file in files {
            if !file.is_empty() {
                self.ensure_loaded(&file)?;
            }
        }
        Ok(())
    }
    pub fn task(&mut self, t: &crate::design::Task) -> Result<()> {
        let k = match t.kind.as_str() {
            "model" if self.design.draft_flat => 1,
            "battle" => 3,
            "model" => 2,
            _ => 1,
        };
        self.mode(k)?;
        self.task_index = self.design.plan.as_ref().and_then(|p| p.tasks.iter().position(|task| task == t));
        self.prompt = t.brief.clone();
        self.reference = false;
        Ok(())
    }
    pub fn history(&mut self, redo: bool) -> Result<()> {
        match self.mode {
            0 => self.design.history(&self.lib, redo),
            3 => self.lab.history(&self.lib, redo),
            _ => self.undo(redo),
        }
    }
    pub fn down(&mut self, pos: Point2D, r: Rect) {
        self.drag = Some((pos, self.camera, r));
        self.typing = false
    }
    pub fn drag_to(&mut self, pos: Point2D) {
        if let Some((start, cam, _)) = self.drag
            && self.is_model()
        {
            let delta = pos - start;
            if delta.length() > 3. {
                self.camera.yaw = cam.yaw - delta.x * 0.45;
                self.camera.pitch = (cam.pitch + delta.y * 0.4).clamp(-84., 84.);
            }
        }
    }
    pub fn release(&mut self, pos: Point2D) {
        if let Some((start, _, r)) = self.drag.take()
            && pos.distance(start) <= 3.
            && let Some(spec) = self.spec()
            && let Some(hit) = scene(spec, self.camera, r.size.x / r.size.y).pick(r, pos)
        {
            self.active = hit.id as usize;
        }
    }
    pub fn commit(&mut self, next: Model3d, record: bool) -> Result<()> {
        let old = self.spec().context(tr("请选择模型", "Choose a model"))?.clone();
        self.lib.replace(&self.current, &old, &next)?;
        if record {
            if self.history.len() >= 40 {
                self.history.remove(0);
            }
            self.history.push(old);
            self.redo.clear();
        }
        self.active = next.active;
        self.cache.insert(self.current.clone(), Media::Model(Arc::new(next)));
        self.entries = self.lib.list()?;
        Ok(())
    }
    pub fn undo(&mut self, redo: bool) -> Result<()> {
        let old = self.spec().context(tr("请选择模型", "Choose a model"))?.clone();
        let next = if redo { &self.redo } else { &self.history }
            .last()
            .cloned()
            .context(tr("暂无记录", "No history yet"))?;
        self.commit(next, false)?;
        if redo {
            self.redo.pop();
            self.history.push(old)
        } else {
            self.history.pop();
            self.redo.push(old)
        }
        Ok(())
    }
    pub fn patch(&mut self, patch: Value) -> Result<()> {
        let mut m = self.spec().context(tr("请选择模型", "Choose a model"))?.clone();
        let name = m.parts[self.active].id.clone();
        change_part(&mut m, &name, &patch)?;
        self.commit(m, true)
    }
    pub fn nudge(&mut self, i: usize, sign: f32) -> Result<()> {
        let p = &self.spec().context(tr("请选择模型", "Choose a model"))?.parts[self.active];
        let (key, mut values, step) = match self.transform {
            0 => ("at", p.at, 2.),
            1 => ("rotate", p.rotate, 5.),
            _ => ("size", p.size, 2.),
        };
        values[i] += sign * step;
        self.patch(json!({(key):values}))
    }
    pub fn add(&mut self, n: usize) -> Result<()> {
        let kind = Solid::ALL[n];
        let mut m = self.spec().context(tr("请选择一个 3D 模型", "Choose a 3D model"))?.clone();
        let id = (1..)
            .map(|i| format!("{} {i}", kind.name()))
            .find(|id| !m.parts.iter().any(|p| p.id == *id))
            .unwrap();
        let mut part = Part::new(id, kind);
        part.size = [42.; 3];
        part.at = [0., 55., 82.];
        m.active = m.parts.len();
        m.parts.push(part);
        self.commit(m, true)
    }
    pub fn remove_part(&mut self) -> Result<()> {
        let mut m = self.spec().context(tr("请选择模型", "Choose a model"))?.clone();
        ensure!(
            m.parts.len() > 1 && !m.parts[self.active].locked,
            tr("不可移除唯一部件或锁定的部件", "Cannot remove a locked part or the last part")
        );
        m.parts.remove(self.active);
        m.active = self.active.min(m.parts.len() - 1);
        self.commit(m, true)
    }
    fn activate(&mut self, file: String) -> Result<()> {
        self.scan()?;
        self.filter = 0;
        self.select(file)
    }
    pub fn import(&mut self, path: &Path) -> Result<()> {
        let file = self.lib.import(path, None)?;
        if let Some(index) = self.task_index
            && let Some(plan) = self.design.plan.as_ref()
        {
            crate::project::attach(&self.lib, plan, index, &file)?;
            self.task_index = None;
        }
        self.activate(file)?;
        self.note(tr("已导入项目", "Imported into project"));
        Ok(())
    }
    pub fn blank(&mut self) -> Result<()> {
        let file = self
            .lib
            .add_model(tr("新建模型", "New Model"), &Model3d { softbox: true, ..Default::default() })?;
        self.activate(file)
    }
    pub fn choose(&mut self, folder: bool) -> Result<()> {
        let Some(path) = crate::platform::choose(folder)? else {
            return Ok(());
        };
        if folder {
            ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
            if let Some(ticket) =
                crate::workfile::history::Recovery::load(&Library::at(crate::workfile::canonical(&path)?))?
            {
                return self.offer_recovery(ticket);
            }
            self.switch_project(crate::existing::editor(&path, false)?)?;
            Ok(())
        } else {
            self.import(&path)
        }
    }
    pub fn open_op(&mut self) -> Result<()> {
        let file = self.lib.path(&self.current)?;
        if self.spec().is_none() {
            if self.is_model() {
                crate::platform::reveal(file)?;
                return Ok(());
            }
            crate::platform::open(file)?;
            return Ok(());
        }
        for path in [
            std::env::var_os("OP_STUDIO_BIN").map(PathBuf::from).unwrap_or_default(),
            #[cfg(windows)]
            tools::find_bin("openpencil-desktop.exe"),
            #[cfg(windows)]
            crate::library::home().join("AppData/Local/Programs/OP Studio/OP Studio.exe"),
            PathBuf::from("/Applications/OP Studio.app/Contents/MacOS/openpencil-desktop"),
            PathBuf::from("/Applications/OP Studio.app/Contents/MacOS/OP Studio"),
            PathBuf::from("/Applications/OpenPencil.app/Contents/MacOS/openpencil-desktop"),
        ] {
            if path.is_file() {
                Command::new(path).arg(file).spawn()?;
                self.note(tr("OP Studio 保存后自动刷新", "Changes refresh when you save in OP Studio"));
                return Ok(());
            }
        }
        anyhow::bail!(tr("请安装 OP Studio 或设置 OP_STUDIO_BIN", "Install OP Studio or set OP_STUDIO_BIN"))
    }
    pub fn export(&mut self) -> Result<()> {
        let path = self.lib.export(&self.current)?;
        crate::platform::reveal(path)?;
        self.note(tr("已保存到项目的 Exports 目录", "Saved in the project's Exports folder"));
        Ok(())
    }
    pub fn type_str(&mut self, input: &str) {
        if self.guidelines.is_some() {
            let result = self.rules_input(input, false);
            return self.report(result);
        }
        if self.preferences.is_some() {
            return;
        }
        if self.center.is_some() {
            return self.center_type(input);
        }
        if self.existing.is_some() {
            let result = self.existing_input(input, false);
            return self.report(result);
        }
        if self.in_workspace() {
            return self.workspace_type(input);
        }
        if self.mode == 0 && self.typing {
            let r = self.design.insert(&self.lib, input, self.select_all, false);
            self.select_all = false;
            self.report(r);
            return;
        }
        if self.typing {
            if self.select_all {
                self.prompt.clear();
                self.select_all = false;
            }
            self.prompt.extend(
                input
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .take(1500usize.saturating_sub(self.prompt.chars().count())),
            );
        }
    }
    pub fn nonbattle(&self) -> bool {
        self.design
            .playable()
            .and_then(|p| p.game.as_ref())
            .is_some_and(|g| !matches!(g, crate::play::Game::Battle { .. }))
    }
    pub fn build_actions(&self) -> Vec<crate::package::Action> {
        let mut actions =
            crate::package::actions(&self.lib, self.design.playable().and_then(|p| p.game.as_ref()));
        if let Some(active) = &self.design.active {
            use crate::package::Action::*;
            if active.meta.runtime == "survival" {
                actions = vec![Desktop];
            }
            actions.retain(|a| match a {
                Export(t) => active.meta.allows(t),
                Desktop => active.meta.allows(std::env::consts::OS),
                PlayWeb | EditMaps => true,
            });
        }
        actions
    }
    pub fn run_build(&mut self, action: crate::package::Action) -> Result<()> {
        use crate::package::Action;
        self.lib.verify_opened()?;
        let survival = self.arena.as_ref().map(|g| g.cfg.clone());
        if survival.is_none() && self.mode == 3 && !self.nonbattle() {
            ensure!(
                self.lab.applied,
                tr("先应用战斗脚本，再打包试玩版", "Apply the battle script before building")
            );
        }
        ensure!(self.busy.is_none(), tr("请等待当前任务结束", "Wait for the current task to finish"));
        let lib = self.lib.clone();
        let (tx, rx) = mpsc::channel();
        self.busy = Some((rx, Instant::now()));
        self.build_pending = true;
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let result = (|| {
                lib.verify_opened()?;
                if let Some(config) = survival {
                    ensure!(action == Action::Desktop, "Use a desktop build for survival");
                    let path = crate::star_pack::pack(&lib, &config)?;
                    return Ok(json!({"path":path,"target":std::env::consts::OS}));
                }
                match action {
                    Action::Desktop => crate::package::build(&lib, std::env::consts::OS, None),
                    Action::Export(target) => crate::package::build(&lib, target, None),
                    Action::PlayWeb | Action::EditMaps => {
                        let map = action == Action::EditMaps;
                        crate::portable::preview(&lib, map).map(|page| json!({"playPage":page,"map":map}))
                    }
                }
            })();
            let _ = tx.send(result);
        }));
        Ok(())
    }
    // Menu builds share the editor's task slot with model generation.
    // Only a build has a source staging directory to finish on close.
    pub(crate) fn wait_for_editor_build(&mut self) -> Result<()> {
        if self.build_pending {
            self.build_pending = false;
            if let Some((rx, _)) = self.busy.take() {
                rx.recv()??;
            }
        }
        Ok(())
    }
    fn poll_task(&mut self) -> Option<Result<Value>> {
        let (rx, _) = self.busy.as_ref()?;
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!(tr("任务进程已退出", "The task process exited")))
            }
        };
        self.busy = None;
        self.batch_running = false;
        self.build_pending = false;
        Some(result)
    }
    pub fn flow_audio(&mut self, kind: crate::audio::flow::Kind) -> Result<()> {
        ensure!(self.busy.is_none(), tr("已有任务运行中", "A task is already running"));
        if self.in_workspace() {
            self.check_workspace()?;
            ensure!(!self.workspace()?.scanning(), tr("正在索引，请稍候", "Indexing. Try again shortly."));
        }
        let Some(prompt) = crate::platform::ask(kind.prompt())? else { return Ok(()) };
        let lib = self.lib.clone();
        let (tx, rx) = mpsc::channel();
        self.busy = Some((rx, Instant::now()));
        self.typing = false;
        self.menu = None;
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let _ = tx.send(crate::audio::flow::generate(&lib, kind, &prompt));
        }));
        Ok(())
    }
    pub fn generation_prompt(&self, k: usize) -> String {
        if k == 4 && self.design.text.trim().is_empty() && !self.design.refs.is_empty() {
            tr(
                "请根据参考画面分析并制作可操作的游戏。",
                "Infer the gameplay from the visual references and build an interactive game.",
            )
            .to_owned()
        } else if k == 4 {
            self.design.text.clone()
        } else {
            self.prompt.clone()
        }
    }
    pub fn run(&mut self, k: usize) -> Result<()> {
        ensure!(self.busy.is_none(), tr("已有任务运行中", "A task is already running"));
        if k == 4 && crate::existing::inspection(&self.design.text) {
            return self.inspect_game();
        }
        let text = self.generation_prompt(k);
        ensure!(!text.trim().is_empty(), tr("请先填写创作描述", "Enter a prompt first"));
        let settings = self.settings.clone();

        let lib = self.lib.clone();
        let assigned =
            if matches!(k, 1 | 2) { self.design.plan.clone().zip(self.task_index) } else { None };
        let src = (self.reference && matches!(k, 1 | 2) && !self.current.is_empty())
            .then(|| self.current.clone());
        let (tx, rx) = mpsc::channel();
        self.busy = Some((rx, Instant::now()));
        self.typing = false;
        self.status.clear();
        std::thread::spawn(crate::i18n::inherit(move || {
            let result =
                crate::dispatch::generate(&lib, &settings, k, &text, src.as_deref()).and_then(|v| {
                    if let Some((plan, index)) = assigned
                        && let Some(file) = v["file"].as_str()
                    {
                        crate::project::attach(&lib, &plan, index, file)?;
                    }
                    if v["manual"] == true {
                        tools::open_flow(&crate::design::context(&lib, &text)?)?
                    }
                    Ok(v)
                });
            let _ = tx.send(result);
        }));
        Ok(())
    }
    pub fn tick(&mut self) -> Result<bool> {
        if self.center.is_some() {
            return self.poll_center();
        }
        if self.existing.is_some() {
            return self.poll_existing();
        }
        if let Some(session) = &mut self.session {
            return Ok(session.machine.as_mut().is_some_and(|m| m.tick()));
        }
        if self.arena.is_some()
            && self.build_pending
            && let Some(result) = self.poll_task()
        {
            let result = result.and_then(|v| {
                self.lib.verify_opened()?;
                crate::platform::reveal(v["path"].as_str().context("Missing build path")?)
            });
            self.survival_build_result(result);
            return Ok(true);
        }
        if let Some(g) = &mut self.arena {
            return Ok(g.tick());
        }
        let catalog_changed = self.poll_workspace()?;
        let mut dirty = self.updater.poll();
        if dirty && self.updater.available.is_some() && self.menu.is_none() {
            self.note(format!(
                "{} · {}",
                self.updater.message,
                tr("项目菜单 > 软件更新", "Project menu > Software update")
            ))
        }
        dirty |= catalog_changed;
        if let Some(replay) = &self.replay {
            self.advance_replay(replay.start.elapsed().as_secs_f32())?;
            dirty = true;
        }
        if self.replay.is_none()
            && self.mode == 3
            && let Some((since, _)) = self.lab.attack
        {
            dirty = true;
            if since.elapsed().as_millis() >= 760 {
                self.lab.attack = None;
            }
        }
        if let Some(result) = self.discovery.poll() {
            if self.panel.open {
                self.refresh_dispatch();
            }
            dirty = true;
            if let Err(e) = result {
                self.note(tr_format!(
                    "{e} · 可重新刷新或手动输入模型 ID",
                    "{e} · Refresh or enter a model ID"
                ));
            }
        }
        if self.immersive
            && self.controls_visible
            && self.menu.is_none()
            && self.last_input.elapsed().as_millis() >= 2600
        {
            self.controls_visible = false;
            dirty = true;
        }
        if let Some(result) = self.poll_task() {
            if self.panel.open {
                self.refresh_dispatch();
            }
            let v = result?;
            if self.lib.project_id().is_some() {
                // A build or preview can finish after its folder is replaced.
                self.check_workspace()?;
            }
            self.menu = None;
            if v.get("key").is_some() && matches!(v["kind"].as_str(), Some("music" | "sfx")) {
                let file = v["file"].as_str().context("Missing audio file")?;
                if self.in_workspace() {
                    self.after_import(file)?;
                } else {
                    crate::platform::reveal(self.lib.0.join(file))?;
                }
                self.note(tr_format!("音频已导入 · {file}", "Audio imported · {file}"));
            } else if let Some(file) = v["workspaceImport"].as_str() {
                self.after_import(file)?;
            } else if v["references"] == true {
                self.refresh_refs()?;
                self.note(tr(
                    "已添加参考 · 生成时仅发送图片和关键帧",
                    "References added. Only images and stills go to the planner.",
                ));
            } else if v["manual"] == true {
                self.note(tr(
                    "提示词已复制，完成 Flow 生图后可拖回工坊",
                    "Prompt copied. Drag the finished image back from Flow.",
                ))
            } else if v.get("batch").is_some() {
                self.finish_batch(&v)?;
            } else if let Some(flag) = v["enabled"].as_bool() {
                self.note(format!(
                    "{}  ·  {}",
                    v["name"].as_str().unwrap_or("ACP"),
                    if flag { tr("已启用", "Enabled") } else { tr("已停用", "Disabled") }
                ));
            } else if v.get("plan").is_some() {
                self.design = crate::design::Design::load(&self.lib)?;
                self.mode(0)?;
                if let Some(err) = v["proposalError"].as_str() {
                    self.note(tr_format!(
                        "草稿已保存，提案创建失败 · {err}",
                        "Draft saved. Proposal failed · {err}"
                    ));
                } else if v["proposalId"].is_string() {
                    self.note(tr(
                        "草稿已保存，请到工作台的「提案」查看",
                        "Draft saved. Review it under Proposals in the workspace.",
                    ));
                } else if self.design.active.is_some() {
                    self.note(tr(
                        "已保存策划草稿，当前可玩版本保持不变",
                        "Draft saved. Play still uses the active game.",
                    ));
                } else if self.design.plan.as_ref().is_some_and(|p| p.game.is_some()) {
                    self.note(tr(
                        "原型已就绪 · 点击右上角播放键或按 F5",
                        "Ready to play. Click the play icon or press F5.",
                    ));
                } else {
                    self.note(tr(
                        "仅收到制作清单，尚未生成玩法。请制作战斗脚本或重新生成。",
                        "Only tasks were returned. Generate again or add a battle script.",
                    ));
                }
            } else if v.get("proposal").is_some() {
                self.note(tr(
                    "战斗提案已保存，请到工作台的「提案」查看",
                    "Battle proposal saved. Review it in the workspace.",
                ));
            } else if v.get("battle").is_some() {
                self.mode(3)?;
                self.lab.reset();
                self.note("已生成战斗草稿 · F5 运行，确认后可应用脚本");
            } else if let Some(file) = v["review"].as_str() {
                crate::platform::open(file)?;
                self.note(if v["solved"] == true {
                    tr("已通关 · 画面验收报告已生成", "Battle won. Visual review ready.")
                } else {
                    tr("没有通关路线，请检查数值", "No winning path. Check the balance.")
                });
            } else if let Some(page) = v["playPage"].as_str() {
                crate::platform::open(page)?;
                self.note(if v["map"] == true {
                    tr("已打开地图工坊 · 修改后请导出地图包", "Map editor opened · Export your changes")
                } else {
                    tr("已在浏览器中打开试玩", "Preview opened in browser")
                })
            } else if let Some(path) = v["path"].as_str() {
                crate::platform::reveal(path)?;
                self.note(tr_format!(
                    "打包完成 · {}",
                    "Build complete · {}",
                    v["target"].as_str().unwrap_or("")
                ))
            } else if let Some(file) = v["file"].as_str() {
                self.activate(file.into())?;
                self.note(if v.get("blender").is_some() {
                    tr(
                        "已导入 GLB · 在「工具设置 → 打开生成日志」中查看 .blend 源文件",
                        "GLB imported. Find the .blend in Tool settings → Open generation logs.",
                    )
                } else {
                    tr("已生成新素材 · 原文件保留", "New asset created. The original is unchanged.")
                })
            } else if let Some(text) = v["text"].as_str() {
                self.select_all = false;
                self.prompt = text.replace('\n', " ");
                self.note(tr("已润色，可继续修改", "Prompt refined. You can keep editing."))
            }
            dirty = true;
        }
        // The workspace refreshes from the explicit index operation. Polling
        // the hidden editor can accidentally replace its project identity.
        if self.workspace.is_some() {
            dirty |= self.busy.is_some();
        } else if self.last_scan.elapsed().as_millis() > 900 {
            if self.lib.project_id().is_some() {
                self.last_scan = Instant::now();
                self.check_workspace()?;
            }
            dirty |= self.scan()?;
            if self.panel.open && (self.busy.is_some() || dirty) {
                self.refresh_dispatch();
            }
            if self.design.flat != crate::design::flat(&self.lib)
                || self.design.draft_flat != crate::design::draft_flat(&self.lib)
            {
                self.design = crate::design::Design::load(&self.lib)?;
                dirty = true
            }
            if self.mode == 3 && (self.lab.load(&self.lib)? || dirty) {
                self.load_actors()?;
                dirty = true
            }
            if crate::design::brief(&self.lib)? != self.design.text {
                self.design = crate::design::Design::load(&self.lib)?;
                dirty = true;
            } else if self.design.plan.is_none()
                && let Some(plan) = crate::design::read_plan(&self.lib, &self.design.text)
            {
                self.design.plan = Some(plan);
                self.design.editing = false;
                dirty = true;
            }
            if self.mode == 0 && !self.design.editing {
                let plan = crate::design::read_plan(&self.lib, &self.design.text);
                if self.design.plan != plan {
                    self.design.plan = plan;
                    self.design.page = 0;
                    self.design.editing = self.design.plan.is_none();
                    dirty = true;
                }
                dirty |= self.refresh_preview_changed()?;
            }
            dirty |= self.busy.is_some();
        }
        if !self.status.is_empty() && self.last_status.elapsed().as_secs() > if self.alert { 16 } else { 7 }
        {
            self.status.clear();
            dirty = true;
        }
        Ok(dirty)
    }
}
