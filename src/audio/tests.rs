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
        Ok((Player::connect(self.bank()?, mixer, None)?, out))
    }
}

// Constant sample values for channel and gain tests. This fixture is consumed
// only by the offline mixer; it is never sent to a physical audio device.
fn wave(value: i16, samples: u32) -> Vec<u8> {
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
    let mut m = Machine::create(&spec, &Default::default(), Profile::Probe, Some(player))?;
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
