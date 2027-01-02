use super::*;
use crate::{
    library,
    program::{Machine, Program},
    runtime::Profile,
};
use rodio::mixer::{MixerSource, mixer};
use std::{fs, path::PathBuf, thread};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Fixture {
    fn new() -> Result<Self> {
        let tmp = Self(std::env::temp_dir().join(format!("nova-sound-{}", library::stamp())));
        let dir = tmp.0.join("audio");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("calibration.wav"), wave(8192, 960))?;
        fs::write(dir.join("negative.WAV"), wave(-8192, 960))?;
        fs::write(dir.join("broken.ogg"), "invalid")?;
        fs::write(dir.join("notes.txt"), "unrelated")?;
        fs::write(dir.join("._ignored.wav"), "unrelated")?;
        Ok(tmp)
    }
    fn bank(&self) -> Result<Bank> {
        Bank::discover(&Library::at(self.0.clone()))
    }
    fn offline(&self) -> Result<(Player, MixerSource)> {
        let (mixer, out) = mixer(1, 24_000);
        Ok((Player::connect(self.bank()?, mixer, 24_000, None)?, out))
    }
}

// Constant sample values for channel and gain tests. This fixture is consumed
// only by the offline mixer; it is never sent to a physical audio device.
pub(super) fn wave(value: i16, samples: u32) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples * 2).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(24_000u32.to_le_bytes());
    file.extend(48_000u32.to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((samples * 2).to_le_bytes());
    for _ in 0..samples {
        file.extend(value.to_le_bytes());
    }
    file
}
fn bgm(name: &str) -> Command {
    Command::Bgm { name: name.into(), volume: None }
}
fn sfx(name: &str) -> Command {
    Command::Sfx { name: name.into(), volume: 0.4, pitch: 2. }
}
fn settle(player: &mut Player) {
    let start = Instant::now();
    while !player.loader.idle() || !player.pending.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(8), "Audio worker timeout");
        thread::sleep(Duration::from_millis(1));
        player.update(vec![]);
    }
}
fn sample(out: &mut MixerSource) -> f32 {
    // Allow the voice's control interval to elapse.
    (0..320).map(|_| out.next().unwrap_or_default()).last().unwrap()
}
#[test]
fn loop_gain_pause_stop_and_late_results() -> Result<()> {
    let tmp = Fixture::new()?;
    let (mut player, mut out) = tmp.offline()?;
    player.update(vec![bgm("calibration")]);
    player.update(vec![bgm("negative")]);
    settle(&mut player);
    for _ in 0..8 {
        assert!((sample(&mut out) + 0.13).abs() < 0.005);
    }
    player.pause(true);
    assert_eq!(sample(&mut out), 0.);
    player.pause(false);
    assert!((sample(&mut out) + 0.13).abs() < 0.005);
    player.update(vec![Command::Volumes { music: Some(0.), effects: None }, bgm("calibration")]);
    assert_eq!(sample(&mut out), 0.);
    player.update(vec![Command::Volumes { music: Some(0.8), effects: None }]);
    settle(&mut player);
    assert!((sample(&mut out) - 0.2).abs() < 0.005);
    player.update(vec![bgm("negative")]);
    player.update(vec![bgm("")]);
    settle(&mut player);
    assert!(player.looping.is_none());
    assert_eq!(sample(&mut out), 0.);
    Ok(())
}
#[test]
fn effects_are_bounded_shared_and_muted() -> Result<()> {
    let tmp = Fixture::new()?;
    let (mut player, mut out) = tmp.offline()?;
    player.update(vec![sfx("calibration")]);
    settle(&mut player);
    assert_eq!(player.cache.len(), 1);
    let values: Vec<f32> = out.by_ref().take(1800).collect();
    // 960 mono frames at 2x. One resampling sample of tolerance.
    let audible = values.iter().filter(|s| s.abs() > 0.001).count();
    assert!((479..=481).contains(&audible), "{audible} audible frames");
    assert!((values[0] - 0.072).abs() < 0.003);
    assert_eq!(values.get(639).copied().unwrap_or_default(), 0.);
    player.update((0..32).map(|_| sfx("calibration")).collect());
    assert_eq!(player.voices.len(), MAX_VOICES);
    player.update(vec![Command::Volumes { music: None, effects: Some(0.) }]);
    assert!(player.voices.is_empty());
    assert_eq!(sample(&mut out), 0.);
    player.update(vec![
        Command::Volumes { music: None, effects: Some(0.5) },
        sfx("shot"),
        sfx("broken"),
        sfx("../bad"),
    ]);
    settle(&mut player);
    assert!(player.failed.contains(&Job::Effect("broken".into())));
    assert_eq!(player.voices.len(), 1);
    assert!(out.by_ref().take(256).any(|value| value.abs() > 0.0001));
    drop(player);
    assert_eq!(sample(&mut out), 0.);
    Ok(())
}
#[test]
fn bank_preserves_names_and_refuses_unsafe_sources() -> Result<()> {
    let tmp = Fixture::new()?;
    let dir = tmp.0.join("audio");
    let bank = tmp.bank()?;
    assert_eq!(bank.files.len(), 3);
    assert!(bank.read("../audio/calibration").is_err());
    let resources = tmp.0.join("resources");
    fs::create_dir(&resources)?;
    bank.copy_to(&resources)?;
    assert_eq!(fs::read_dir(resources.join("audio"))?.count(), 3);
    assert_eq!(fs::read(resources.join("audio/negative.WAV"))?, wave(-8192, 960));
    fs::write(dir.join("CALIBRATION.mp3"), "other")?;
    assert!(tmp.bank().is_err());
    fs::remove_file(dir.join("CALIBRATION.mp3"))?;
    fs::File::create(dir.join("large.m4a"))?.set_len(64 * 1024 * 1024 + 1)?;
    assert!(tmp.bank().is_err());
    fs::remove_file(dir.join("large.m4a"))?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("calibration.wav"), dir.join("linked.wav"))?;
        assert!(tmp.bank().is_err());
    }
    fs::rename(&dir, tmp.0.join("old-audio"))?;
    fs::create_dir(&dir)?;
    fs::write(dir.join("calibration.wav"), wave(2200, 480))?;
    assert!(bank.read("calibration").is_err());
    Ok(())
}
#[test]
fn quickjs_signals_and_finish_release_the_mixer() -> Result<()> {
    let tmp = Fixture::new()?;
    let (player, mut out) = tmp.offline()?;
    let spec = Program {
        portrait: false,
        goal: "Test".into(),
        controls: "Space".into(),
        systems: vec!["Loop".into()],
        code: r#"
        function frame(dt,i,g) {
            g.bgm("calibration",0.8);
            g.text(g.capabilities.audio,1,1);
            if (i.hit.space) g.finish(true,"Complete");
        }"#
        .into(),
    };
    let probe = Machine::new(&spec, &Default::default())?;
    assert_eq!(probe.commands[0][1], "false");
    let mut m = Machine::create(&spec, &Default::default(), Profile::Probe, Some(player), None)?;
    assert_eq!(m.commands[0][1], "true");
    let start = Instant::now();
    while sample(&mut out) == 0. {
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(1));
        m.step(0.01)?;
    }
    m.pause(true);
    assert_eq!(sample(&mut out), 0.);
    m.pause(false);
    assert!(sample(&mut out) > 0.);
    m.input.key("space", true);
    m.step(0.01)?;
    assert!(m.end.is_some());
    assert_eq!(sample(&mut out), 0.);
    Ok(())
}

#[test]
fn vorbis_goes_through_the_real_resampling_mixer() -> Result<()> {
    let tmp = Fixture::new()?;
    // Existing example, consumed by the offline mixer only. Vorbis decoders
    // can expose an empty initial span before the first nonempty packet.
    fs::copy("examples/starfall-trail-3d/audio/bgm_lobby.ogg", tmp.0.join("audio/lobby.ogg"))?;
    let (mut player, mut out) = tmp.offline()?;
    player.update(vec![bgm("lobby")]);
    settle(&mut player);
    assert!(out.by_ref().take(48_000).any(|s| s.abs() > 0.00001), "silent Vorbis");
    Ok(())
}

#[test]
fn seekable_aac_supports_trailing_index_and_loops() -> Result<()> {
    let tmp = Fixture::new()?;
    // 100 ms mono test pulse (44100 Hz PCM, amplitude 0.25 for frames
    // 801..1700) encoded to AAC-LC, with the moov index after mdat.
    fs::write(tmp.0.join("audio/pulse.m4a"), include_bytes!("pulse.m4a"))?;
    let (mut player, mut out) = tmp.offline()?;
    player.update(vec![bgm("pulse")]);
    settle(&mut player);
    for _ in 0..3 {
        let samples = out.by_ref().take(7200).collect::<Vec<_>>();
        assert!(samples.iter().any(|s| s.abs() > 0.001), "silent AAC music");
    }
    player.update(vec![bgm(""), sfx("pulse")]);
    settle(&mut player);
    out.by_ref().take(300).for_each(drop);
    assert!(out.by_ref().take(6000).any(|s| s.abs() > 0.001), "silent AAC effect");
    Ok(())
}

#[test]
fn fractional_pitch_does_not_overflow_sample_positions() -> Result<()> {
    let tmp = Fixture::new()?;
    let mut data = wave(8192, 132300);
    data[24..28].copy_from_slice(&44100u32.to_le_bytes());
    data[28..32].copy_from_slice(&88200u32.to_le_bytes());
    fs::write(tmp.0.join("audio/long.wav"), data)?;
    let (mixer, mut out) = mixer(1, 48000);
    let mut player = Player::connect(tmp.bank()?, mixer, 48000, None)?;
    player.update(vec![Command::Sfx { name: "long".into(), volume: 1., pitch: 2.137 }]);
    settle(&mut player);
    let audible = out.by_ref().take(80000).filter(|s| s.abs() > 0.01).count();
    let expected = (3.0f64 * 48000. / 2.137).round() as usize;
    assert!(audible.abs_diff(expected) <= 2, "{audible} frames vs {expected}");
    Ok(())
}

#[test]
fn resampling_preserves_channel_order_and_exact_duration() {
    for src in [8000, 44_100, 96_000, 192_000] {
        for dest in [8000, 48_000, 96_001] {
            for pitch in [0.25f32, 1., 2.137, 4.] {
                let frames = 1027;
                let stereo = [0.125f32, -0.75].repeat(frames);
                let input = SamplesBuffer::new(2, src, stereo);
                let expected = (frames as f64 * dest as f64 / (src as f64 * pitch as f64)).ceil() as usize;
                let output = FixedRate::new(input, dest, pitch).take(2 * expected + 8).collect::<Vec<_>>();
                assert!(output.len().is_multiple_of(2));
                assert!((output.len() / 2).abs_diff(expected) <= 1);
                assert!(output.chunks_exact(2).all(|s| s == [0.125, -0.75]));
            }
        }
    }
}
