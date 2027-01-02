//! One outstanding decoder job per game. Stream long tracks from bounded
//! compressed bytes. Short effects are cached as shared, ready-to-mix PCM.
use super::{Bank, FixedRate};
use anyhow::{Result, ensure};
use rodio::{Decoder, Source, buffer::SamplesBuffer};
use std::{io::Cursor, sync::mpsc, thread};

pub(super) type Track = Box<dyn Source<Item = f32> + Send>;
pub(super) enum Sound {
    Music(Track),
    Effect(SamplesBuffer),
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Job {
    Music(String),
    Effect(String),
}
impl Job {
    fn run(&self, bank: &Bank, output_rate: u32) -> Result<Sound> {
        let key = match self {
            Self::Music(k) | Self::Effect(k) => k,
        };
        if !bank.files.contains_key(key)
            && let Self::Effect(_) = self
        {
            return Ok(Sound::Effect(effect(key)));
        }
        let bytes = bank.read(key)?;
        let decoder = Decoder::builder().with_byte_len(bytes.len() as u64).with_data(Cursor::new(bytes));
        match self {
            Self::Music(_) => {
                let source = decoder.build_looped()?;
                check_format(&source)?;
                Ok(Sound::Music(Box::new(FixedRate::new(source, output_rate, 1.))))
            }
            Self::Effect(_) => {
                let source = decoder.build()?;
                check_format(&source)?;
                let rate = source.sample_rate();
                let channels = source.channels();
                let count = effect_limit(rate, channels);
                let data: Vec<f32> = source.take(count + 1).collect();
                ensure!(
                    !data.is_empty() && data.len() <= count && data.iter().all(|s| s.is_finite()),
                    "Invalid or oversized sound effect"
                );
                Ok(Sound::Effect(SamplesBuffer::new(channels, rate, data)))
            }
        }
    }
}
pub(super) fn effect_limit(rate: u32, channels: u16) -> usize {
    (rate as usize * channels as usize * 5).min(480_000)
}
pub(super) fn check_format(source: &impl Source) -> Result<()> {
    ensure!(
        (1..=2).contains(&source.channels()) && (8000..=192000).contains(&source.sample_rate()),
        "Unsupported sample format"
    );
    Ok(())
}

// Short non-musical feedback for the built-in game controls when no project
// file overrides the cue. Custom results are never synthesized from a path.
pub fn builtin(key: &str) -> bool {
    matches!(
        key,
        "shot"
            | "rail"
            | "flame"
            | "boom"
            | "barrel"
            | "kill"
            | "pickup"
            | "upgrade"
            | "odReady"
            | "hurt"
            | "win"
            | "lose"
            | "click"
    )
}
fn effect(key: &str) -> SamplesBuffer {
    let (seconds, frequency, noise) = match key {
        "boom" | "barrel" | "kill" => (0.28, 95., 0.6),
        "shot" | "rail" | "flame" => (0.11, 210., 0.48),
        "hurt" | "lose" => (0.21, 160., 0.28),
        "pickup" | "upgrade" | "odReady" | "win" => (0.15, 920., 0.02),
        _ => (0.055, 680., 0.08),
    };
    let rate = 24_000;
    let count = (rate as f32 * seconds) as usize;
    let mut seed = 513u32;
    let data = (0..count)
        .map(|i| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let t = i as f32 / rate as f32;
            let hiss = seed as f32 / u32::MAX as f32 * 2. - 1.;
            let tone = (t * frequency * std::f32::consts::TAU * (1. - 0.32 * t / seconds)).sin();
            (hiss * noise + tone * (1. - noise)) * 0.19 * (1. - t / seconds).powi(3) * (t * 1200.).min(1.)
        })
        .collect::<Vec<_>>();
    SamplesBuffer::new(1, rate, data)
}

pub(super) struct Loader {
    requests: mpsc::SyncSender<Job>,
    completed: mpsc::Receiver<(Job, Result<Sound>)>,
    busy: bool,
}
impl Loader {
    pub fn start(bank: Bank, rate: u32) -> Result<Self> {
        let (requests, inbox) = mpsc::sync_channel::<Job>(1);
        let (out, completed) = mpsc::sync_channel(1);
        thread::Builder::new().name("nova-audio".into()).spawn(move || {
            while let Ok(job) = inbox.recv() {
                let result = std::panic::catch_unwind(|| job.run(&bank, rate))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("Audio decoder failed")));
                if out.send((job, result)).is_err() {
                    break;
                }
            }
        })?;
        Ok(Self { requests, completed, busy: false })
    }
    pub fn idle(&self) -> bool {
        !self.busy
    }
    pub fn request(&mut self, job: Job) {
        if self.requests.try_send(job).is_ok() {
            self.busy = true;
        }
    }
    pub fn poll(&mut self) -> Option<(Job, Result<Sound>)> {
        let result = self.completed.try_recv().ok()?;
        self.busy = false;
        Some(result)
    }
}
