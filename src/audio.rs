//! Each playing workbench script owns a mixer. No playback state belongs to
//! the editor, to a probe, or to the next game after a restart.
mod assets;
mod decode;
pub mod flow;
mod rate;
#[cfg(test)]
mod tests;

use crate::library::Library;
use anyhow::Result;
pub use assets::Bank;
pub use decode::builtin;
use decode::{Job, Loader, Sound};
use rate::FixedRate;
use rodio::Source;
use rodio::{OutputStream, OutputStreamBuilder, buffer::SamplesBuffer, mixer::Mixer};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

const MAX_VOICES: usize = 12;
const MAX_CACHE: usize = 16;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Command {
    Bgm { name: String, volume: Option<f32> },
    Sfx { name: String, volume: f32, pitch: f32 },
    Volumes { music: Option<f32>, effects: Option<f32> },
}

struct Controls {
    gain: AtomicU32,
    pause: AtomicBool,
}
// A voice has exactly two owners: the mixer callback and the game. An
// unshared handle means the other side has stopped. Attach the actual source
// directly to avoid inserting a queue of silence before each short effect.
struct Voice(Arc<Controls>);
impl Voice {
    fn start(mixer: &Mixer, source: impl Source + Send + 'static, gain: f32, paused: bool) -> Self {
        let handle = Self(Arc::new(Controls {
            gain: AtomicU32::new(gain.to_bits()),
            pause: AtomicBool::new(paused),
        }));
        let state = handle.0.clone();
        mixer.add(source.pausable(paused).amplify(gain).stoppable().periodic_access(
            Duration::from_millis(2),
            move |source| {
                if Arc::strong_count(&state) == 1 {
                    source.stop();
                    return;
                }
                let amp = source.inner_mut();
                amp.set_factor(f32::from_bits(state.gain.load(Ordering::Relaxed)));
                amp.inner_mut().set_paused(state.pause.load(Ordering::Relaxed));
            },
        ));
        handle
    }
    fn set_volume(&self, volume: f32) {
        self.0.gain.store(volume.to_bits(), Ordering::Relaxed);
    }
    fn finished(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }
}

struct Cue {
    name: String,
    volume: f32,
    pitch: f32,
    at: Instant,
}
pub struct Player {
    names: HashSet<String>,
    loader: Loader,
    mixer: Mixer,
    rate: u32,
    music: f32,
    effects: f32,
    track: Option<String>,
    looping: Option<Voice>,
    voices: VecDeque<(f32, Voice)>,
    pending: VecDeque<Cue>,
    cache: BTreeMap<String, SamplesBuffer>,
    failed: HashSet<Job>,
    paused: bool,
    // Dropped after the voices. Only the live backend opens a device.
    _stream: Option<OutputStream>,
}
impl Player {
    pub fn open(lib: &Library) -> Result<Option<Self>> {
        let bank = Bank::discover(lib)?;
        let Ok(mut stream) = OutputStreamBuilder::open_default_stream() else { return Ok(None) };
        stream.log_on_drop(false);
        Self::connect(bank, stream.mixer().clone(), stream.config().sample_rate(), Some(stream)).map(Some)
    }
    fn connect(bank: Bank, mixer: Mixer, rate: u32, stream: Option<OutputStream>) -> Result<Self> {
        let names = bank.files.keys().cloned().collect();
        Ok(Self {
            names,
            loader: Loader::start(bank, rate)?,
            mixer,
            rate,
            music: 0.52,
            effects: 0.72,
            track: None,
            looping: None,
            voices: VecDeque::new(),
            pending: VecDeque::new(),
            cache: BTreeMap::new(),
            failed: HashSet::new(),
            paused: false,
            _stream: stream,
        })
    }
    pub fn pause(&mut self, pause: bool) {
        self.paused = pause;
        if pause {
            self.pending.clear();
            self.voices.clear();
        }
        self.update_music();
    }
    fn update_music(&self) {
        if let Some(track) = &self.looping {
            track.set_volume(self.music);
            track.0.pause.store(self.paused || self.music <= 0.001, Ordering::Relaxed);
        }
    }
    fn command(&mut self, command: Command) {
        match command {
            Command::Bgm { name, volume } => {
                if !name.is_empty() && !self.names.contains(&name) {
                    return;
                }
                if let Some(value) = volume {
                    self.music = value.clamp(0., 1.)
                }
                if self.track.as_deref() != Some(&name) {
                    self.looping = None;
                    self.track = (!name.is_empty()).then_some(name);
                }
                self.update_music();
            }
            Command::Volumes { music, effects } => {
                if let Some(value) = music {
                    self.music = value.clamp(0., 1.);
                    self.update_music();
                }
                if let Some(value) = effects {
                    self.effects = value.clamp(0., 1.);
                    if self.effects <= 0.001 {
                        self.pending.clear();
                        self.voices.clear();
                    }
                    for (volume, sink) in &self.voices {
                        sink.set_volume(*volume * self.effects)
                    }
                }
            }
            Command::Sfx { name, volume, pitch } => {
                if self.paused
                    || volume * self.effects <= 0.001
                    || (!self.names.contains(&name) && !builtin(&name))
                {
                    return;
                }
                if self.pending.len() >= MAX_VOICES {
                    self.pending.pop_front();
                }
                self.pending.push_back(Cue {
                    name,
                    volume: volume.clamp(0., 1.),
                    pitch: pitch.clamp(0.25, 4.),
                    at: Instant::now(),
                });
            }
        }
    }
    fn ready(&mut self, job: Job, sound: Sound) {
        match (job, sound) {
            (Job::Music(key), Sound::Music(source)) if self.track.as_ref() == Some(&key) => {
                self.looping =
                    Some(Voice::start(&self.mixer, source, self.music, self.paused || self.music <= 0.001));
            }
            (Job::Effect(key), Sound::Effect(buffer)) => {
                if self.cache.len() >= MAX_CACHE {
                    self.cache.pop_first();
                }
                self.cache.insert(key, buffer);
            }
            _ => (), // The selected track changed while decoding.
        }
    }
    fn play_effects(&mut self) {
        self.voices.retain(|(_, s)| !s.finished());
        self.pending.retain(|cue| {
            if cue.at.elapsed() > Duration::from_millis(500)
                || self.failed.contains(&Job::Effect(cue.name.clone()))
            {
                return false;
            }
            let Some(clip) = self.cache.get(&cue.name) else { return true };
            if self.voices.len() >= MAX_VOICES {
                self.voices.pop_front();
            }
            let source = FixedRate::new(clip.clone(), self.rate, cue.pitch);
            let voice = Voice::start(&self.mixer, source, cue.volume * self.effects, false);
            self.voices.push_back((cue.volume, voice));
            false
        });
    }
    pub fn update(&mut self, commands: Vec<Command>) {
        for command in commands {
            self.command(command)
        }
        if let Some((job, result)) = self.loader.poll() {
            match result {
                Ok(sound) => self.ready(job, sound),
                Err(e) => {
                    eprintln!("Audio {job:?}: {e:#}");
                    self.failed.insert(job);
                }
            }
        }
        if self.paused {
            return;
        }
        self.play_effects();
        if self.loader.idle() {
            if let Some(track) = &self.track
                && self.looping.is_none()
                && self.music > 0.001
                && !self.failed.contains(&Job::Music(track.clone()))
            {
                self.loader.request(Job::Music(track.clone()));
            } else if let Some(cue) = self.pending.front() {
                self.loader.request(Job::Effect(cue.name.clone()));
            }
        }
    }
}
