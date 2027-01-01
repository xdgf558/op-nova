//! A fixed-rate source shields the mixer from zero-length Vorbis headers and
//! from the u32 rate × position overflow in rodio 0.21's rate converter.
//! Keep exactly two frames, including for long looped tracks.
use rodio::Source;
use std::time::Duration;

const SCALE: u64 = 65536;
pub(super) struct FixedRate<S> {
    source: S,
    channels: u16,
    rate: u32,
    increment: u64,
    period: u64,
    phase: u64,
    channel: u16,
    current: Option<[f32; 2]>,
    next: Option<[f32; 2]>,
}
impl<S: Source> FixedRate<S> {
    pub fn new(mut source: S, rate: u32, pitch: f32) -> Self {
        let channels = source.channels();
        debug_assert!(matches!(channels, 1 | 2) && rate != 0);
        let increment = (source.sample_rate() as f64 * pitch as f64 * SCALE as f64).round() as u64;
        let current = frame(&mut source, channels);
        let next = frame(&mut source, channels);
        Self {
            source,
            channels,
            rate,
            increment,
            period: rate as u64 * SCALE,
            phase: 0,
            channel: 0,
            current,
            next,
        }
    }
}
fn frame(source: &mut impl Source, channels: u16) -> Option<[f32; 2]> {
    let l = source.next()?;
    let r = if channels == 2 { source.next()? } else { l };
    (l.is_finite() && r.is_finite()).then_some([l, r])
}
impl<S: Source> Iterator for FixedRate<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        while self.phase >= self.period {
            self.phase -= self.period;
            self.current = self.next;
            self.current?;
            self.next = frame(&mut self.source, self.channels);
        }
        let index = self.channel as usize;
        let a = self.current?[index];
        let b = self.next.map_or(a, |v| v[index]);
        let value = a + (b - a) * (self.phase as f64 / self.period as f64) as f32;
        self.channel += 1;
        if self.channel == self.channels {
            self.channel = 0;
            self.phase += self.increment;
        }
        Some(value)
    }
}
impl<S: Source> Source for FixedRate<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
