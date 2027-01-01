//! Each playable project owns an isolated JavaScript context. Only an input
//! snapshot, bounded drawing commands and scoped services cross the runtime boundary.
use crate::runtime::{Profile, Store};
use anyhow::{Context as _, Result, bail, ensure};
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

pub const W: f32 = 1280.;
pub const H: f32 = 720.;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Program {
    #[serde(default)]
    pub portrait: bool,
    pub goal: String,
    pub controls: String,
    pub systems: Vec<String>,
    pub code: String,
}
impl Program {
    pub fn size(&self) -> (f32, f32) {
        if self.portrait { (H, W) } else { (W, H) }
    }
    pub fn check(&self) -> Result<()> {
        use crate::play::valid;
        ensure!(
            valid(&self.controls, 120)
                && valid(&self.goal, 90)
                && (1..=8).contains(&self.systems.len())
                && self.systems.iter().all(|s| valid(s, 100)),
            "请简化操作说明、目标与系统描述"
        );
        ensure!(!self.code.is_empty() && self.code.len() <= 512 * 1024, "脚本为空或过长");
        Ok(())
    }
    pub fn dimension(&self) -> Result<&'static str> {
        let run = Machine::new(self, &Default::default())?;
        let camera = run.commands.iter().any(|c| c[0] == "camera");
        if camera {
            crate::space::build(
                &run.commands,
                &BTreeMap::new(),
                run.size.0 / run.size.1,
                &run.motion.objects,
            )?;
        }
        let objects = run.commands.iter().any(|c| {
            matches!(
                c[0].as_str(),
                Some("box" | "sphere" | "cylinder" | "cone" | "ring3d" | "model" | "actor")
            )
        });
        ensure!(camera == objects, "3D 场景的首帧需要同时设置相机和几何体");
        Ok(if camera { "3D" } else { "2D" })
    }
    pub fn probe(&self) -> Result<()> {
        let mut run = Machine::new(self, &Default::default())?;
        ensure!(!run.commands.is_empty(), "脚本未绘制初始画面");
        run.input.down.insert("w".into(), true);
        run.input.click = true;
        run.input.fire = true;
        for _ in 0..4 {
            run.step(1. / 60.)?;
        }
        Ok(())
    }
}
#[derive(Serialize, Default)]
pub struct Input {
    pub down: BTreeMap<String, bool>,
    pub hit: BTreeMap<String, bool>,
    pub mx: f32,
    pub my: f32,
    pub dx: f32,
    pub dy: f32,
    pub fire: bool,
    pub click: bool,
}
impl Input {
    pub fn key(&mut self, key: &str, pressed: bool) {
        if pressed {
            if !self.down.contains_key(key) {
                self.hit.insert(key.to_owned(), true);
            }
            self.down.insert(key.to_owned(), true);
        } else {
            self.down.remove(key);
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Restart {
    Session,
    Snapshot,
}
#[derive(Debug, Deserialize)]
pub struct Ending {
    pub won: bool,
    pub message: String,
    pub language: Option<String>,
    pub restart: Option<Restart>,
}
impl Ending {
    fn error(e: &anyhow::Error) -> Self {
        Self { won: false, message: e.to_string(), language: None, restart: None }
    }
}
pub struct Machine {
    ctx: Context,
    profile: Profile,
    store: Rc<RefCell<Store>>,
    audio: Option<crate::audio::Player>,
    deadline: Rc<Cell<Instant>>,
    interrupts: Rc<Cell<usize>>,
    pub commands: Rc<Vec<Value>>,
    pub motion: crate::motion::Motion,
    pub end: Option<Ending>,
    pub size: (f32, f32),
    pub input: Input,
    pub paused: bool,
    previous: Instant,
}
fn js_err(err: rquickjs::CaughtError<'_>) -> anyhow::Error {
    anyhow::anyhow!("玩法脚本错误 · {}", err.to_string().chars().take(160).collect::<String>())
}
impl Machine {
    pub(crate) fn restart(
        &mut self,
        spec: &Program,
        art: &BTreeMap<String, String>,
        lib: Option<&crate::library::Library>,
    ) -> Result<()> {
        // Reuse the original disk revision with the local slots. A second
        // window may have written new progress while the result was visible.
        let store = match self.end.as_ref().and_then(|end| end.restart) {
            Some(Restart::Session) => {
                self.profile = Profile::Session(self.end.as_ref().and_then(|end| end.language.clone()));
                None
            }
            Some(Restart::Snapshot) => Some(self.store.clone()),
            None => None,
        };
        // Release an exclusive device before creating its replacement.
        self.audio = None;
        match Self::launch(spec, art, self.profile.clone(), lib, store) {
            Ok(next) => *self = next,
            Err(e) => {
                let last = self.end.take();
                self.end = Some(Ending {
                    restart: last.as_ref().and_then(|end| end.restart),
                    language: last.and_then(|end| end.language),
                    ..Ending::error(&e)
                });
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn new(spec: &Program, art: &BTreeMap<String, String>) -> Result<Self> {
        Self::play(spec, art, Profile::Probe, None)
    }
    pub fn play(
        spec: &Program,
        art: &BTreeMap<String, String>,
        profile: Profile,
        lib: Option<&crate::library::Library>,
    ) -> Result<Self> {
        Self::launch(spec, art, profile, lib, None)
    }
    fn launch(
        spec: &Program,
        art: &BTreeMap<String, String>,
        profile: Profile,
        lib: Option<&crate::library::Library>,
        store: Option<Rc<RefCell<Store>>>,
    ) -> Result<Self> {
        let audio = if let Some(lib) = lib
            && (profile.identity().is_some() || matches!(profile, Profile::Session(_)))
        {
            crate::audio::Player::open(lib)?
        } else {
            None
        };
        Self::create(spec, art, profile, audio, store)
    }
    pub(crate) fn create(
        spec: &Program,
        art: &BTreeMap<String, String>,
        profile: Profile,
        audio: Option<crate::audio::Player>,
        store: Option<Rc<RefCell<Store>>>,
    ) -> Result<Self> {
        spec.check()?;
        let store =
            store.unwrap_or_else(|| Rc::new(RefCell::new(Store::new(&profile, &crate::tools::support()))));
        let caps = profile.capabilities(&store.borrow(), audio.is_some()).to_string();
        let runtime = Runtime::new().map_err(|e| anyhow::anyhow!("{e}"))?;
        runtime.set_memory_limit(48 * 1024 * 1024);
        runtime.set_max_stack_size(384 * 1024);
        let deadline = Rc::new(Cell::new(Instant::now() + Duration::from_millis(350)));
        let limit = deadline.clone();
        let interrupts = Rc::new(Cell::new(0usize));
        let count = interrupts.clone();
        // Require both VM activity and elapsed time. A suspended desktop may
        // spend seconds descheduled between two otherwise cheap operations.
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let n = count.get() + 1;
            count.set(n);
            n > 4096 || (n > 128 && Instant::now() >= limit.get())
        })));
        let ctx = Context::full(&runtime).map_err(|e| anyhow::anyhow!("{e}"))?;
        let roles = serde_json::to_string(&art.keys().collect::<Vec<_>>())?;
        let source = include_str!("game_bridge.js")
            .replace("__NOVA_W__", &spec.size().0.to_string())
            .replace("__NOVA_H__", &spec.size().1.to_string())
            .replace("__NOVA_PROGRAM__", &spec.code);
        ctx.with(|cx| -> Result<()> {
            let boot: Function = cx.eval(source).catch(&cx).map_err(js_err)?;
            let read = store.clone();
            let load = Function::new(cx.clone(), move |key: String| read.borrow().load(&key))
                .catch(&cx)
                .map_err(js_err)?;
            let write = store.clone();
            let save = Function::new(cx.clone(), move |key: String, value: String| {
                write.borrow_mut().save(key, value)
            })
            .catch(&cx)
            .map_err(js_err)?;
            let function: Function = boot.call((caps, roles, load, save)).catch(&cx).map_err(js_err)?;
            cx.globals().set("__step", function).catch(&cx).map_err(js_err)?;
            Ok(())
        })?;
        let mut m = Self {
            size: spec.size(),
            ctx,
            profile,
            store,
            audio,
            deadline,
            interrupts,
            commands: Rc::new(vec![]),
            motion: Default::default(),
            end: None,
            input: Input { mx: spec.size().0 * 0.5, my: spec.size().1 * 0.5, ..Default::default() },
            paused: false,
            previous: Instant::now(),
        };
        m.step(1. / 60.)?;
        Ok(m)
    }
    pub fn step(&mut self, dt: f32) -> Result<()> {
        if self.end.is_some() || self.paused {
            return Ok(());
        }
        let keys = serde_json::to_string(&self.input)?;
        self.interrupts.set(0);
        self.deadline.set(Instant::now() + Duration::from_millis(100));
        let output = self.ctx.with(|cx| -> Result<String> {
            let f: Function = cx.globals().get("__step").catch(&cx).map_err(js_err)?;
            f.call((dt, keys)).catch(&cx).map_err(js_err)
        })?;
        ensure!(output.len() < 2_400_000, "帧数据超过上限");
        #[derive(Deserialize)]
        struct Frame(Vec<Value>, Option<Ending>, Vec<crate::audio::Command>);
        let Frame(commands, end, audio) = serde_json::from_str(&output).context("游戏帧格式无效")?;
        ensure!(audio.len() <= 32, "Too many audio commands");
        ensure!(commands.len() <= 16384, "绘制指令过多");
        for c in &commands {
            let Some(kind) = c.get(0).and_then(Value::as_str) else { bail!("绘制指令无效") };
            let valid = match kind {
                "camera" | "box" | "sphere" | "cylinder" | "cone" | "ring3d" | "model" | "groundTex"
                | "light" | "actor" => true,
                "rect" | "strokeRect" | "line" | "sprite" => {
                    c[1].is_number() || kind == "sprite" && c[1].is_string()
                }
                "circle" | "ring" | "poly" | "text" | "gradient" | "glow" => true,
                _ => false,
            };
            ensure!(valid, "未知绘制指令或非有限坐标");
        }
        self.motion.advance(&commands, dt)?;
        self.commands = Rc::new(commands);
        self.end = end;
        if self.end.is_some() {
            self.audio = None;
        } else if let Some(player) = &mut self.audio {
            player.update(audio);
        }
        self.input.hit.clear();
        self.input.click = false;
        self.input.dx = 0.;
        self.input.dy = 0.;
        Ok(())
    }
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = (now - self.previous).as_secs_f32().min(0.05);
        self.previous = now;
        if self.paused || self.end.is_some() {
            return false;
        }
        if let Err(e) = self.step(dt) {
            self.audio = None;
            self.end = Some(Ending::error(&e));
        }
        true
    }
    pub fn pause(&mut self, pause: bool) {
        self.paused = pause;
        if let Some(player) = &mut self.audio {
            player.pause(pause);
        }
        self.previous = Instant::now();
        self.input = Input { mx: self.input.mx, my: self.input.my, ..Default::default() };
    }
}
impl crate::studio::Nova {
    pub fn machine_mut(&mut self) -> Option<&mut Machine> {
        self.session.as_mut()?.machine.as_mut()
    }
    pub fn restart_program(&mut self) -> Result<()> {
        if let Some(s) = &mut self.session
            && let crate::play::Game::Script { program } = &s.game
        {
            let previous = s.machine.as_mut().context("Script runtime unavailable")?;
            self.lib.verify_opened()?;
            previous.restart(program, &s.art, Some(&self.lib))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_state_input_and_end_event() -> Result<()> {
        let spec = Program {
            portrait: false,
            goal: "Test".into(),
            controls: "Space".into(),
            systems: vec!["Collect".into()],
            code: r##"
            let x=0;
            function frame(dt,i,g){
                if(i.down.right)x+=1;
                g.rect(0,0,1280,720,"#111111");g.circle(x,4,10,"#77aeff");
                if(i.hit.space&&x===2)g.finish(true,"done");
            }"##
            .into(),
        };
        spec.probe()?;
        let mut machine = Machine::new(&spec, &Default::default())?;
        machine.input.key("right", true);
        machine.step(0.01)?;
        assert_eq!(machine.commands[1][1], 1);
        machine.input.key("space", true);
        machine.step(0.01)?;
        let result = machine.end.unwrap();
        assert!(result.won && result.message == "done" && result.language.is_none());
        Ok(())
    }
    #[test]
    fn script_budget_and_host_boundary() {
        for src in [
            "function frame(){for(;;){}}",
            "function frame(){require('fs')}",
            "function frame(){process.exit()}",
            "function frame(){}",
        ] {
            let p = Program {
                portrait: false,
                goal: "Test".into(),
                controls: "A".into(),
                systems: vec!["Idle".into()],
                code: src.into(),
            };
            assert!(p.probe().is_err());
        }
    }
}
