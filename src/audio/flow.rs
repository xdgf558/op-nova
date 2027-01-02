//! User-initiated Google Flow jobs. Only the task's own browser download enters the bank.
use super::{Bank, assets::MAX_FILE, decode};
use crate::{
    i18n::tr,
    library::{Library, stamp},
    routing::{FLOW, Settings},
    tools, workfile,
};
use anyhow::{Context, Result, bail, ensure};
use rodio::{Decoder, Source};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Music,
    Effect,
}

impl Kind {
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Music => tr(
                "Google Flow Music · 描述原创游戏配乐。提交可能使用 Google 账号额度，首次请登录。",
                "Google Flow Music · Describe an original score. Sign in if asked. Google credits may apply.",
            ),
            Self::Effect => tr(
                "Google Flow · 描述 5 秒内的音效。按网页提示选择视频并下载单条音轨，可能使用账号额度。",
                "Google Flow · Describe a sound up to 5s. Select a video if asked and download one stem. Credits may apply.",
            ),
        }
    }
}

// Keep the identity captured before opening Chrome, even for a legacy Design Lab.
struct Destination {
    project: String,
    audio: Option<String>,
}

impl Destination {
    fn capture(lib: &Library) -> Result<Self> {
        lib.verify_opened()?;
        let project = workfile::directory_id(&lib.0)?;
        let bank = Bank::discover(lib)?;
        bank.can_add(1)?;
        Ok(Self { project, audio: bank.directory().map(str::to_owned) })
    }

    fn check(&self, lib: &Library) -> Result<()> {
        lib.verify_opened()?;
        ensure!(
            workfile::directory_id(&lib.0)? == self.project
                && (lib.project_id().is_some() || !workfile::present(&lib.0.join("nova.json"))?),
            "Project changed"
        );
        Ok(())
    }

    fn save(&self, lib: &Library, kind: Kind, ext: &str, bytes: &[u8]) -> Result<String> {
        self.check(lib)?;
        let _guard = lib.lock()?;
        self.check(lib)?;
        let bank = Bank::discover(lib)?;
        bank.can_add(bytes.len() as u64)?;
        ensure!(self.audio.as_deref() == bank.directory(), "Audio folder changed");
        let dir = lib.0.join("audio");
        if bank.directory().is_none() {
            fs::create_dir(&dir)?;
        }
        let directory = workfile::directory_id(&dir)?;
        ensure!(self.audio.as_ref().is_none_or(|id| id == &directory), "Audio folder changed");
        let prefix = if kind == Kind::Music { "bgm" } else { "sfx" };
        let key = (1..=257)
            .map(|i| format!("{prefix}-{i:03}"))
            .find(|k| !bank.files.keys().any(|name| k.eq_ignore_ascii_case(name)))
            .context("Audio bank full")?;
        let name = format!("{key}.{ext}");
        let target = dir.join(&name);
        let staged = dir.join(format!(".flow-{}", stamp()));
        let mut output = fs::File::create_new(&staged)?;
        let result = (|| -> Result<()> {
            output.write_all(bytes)?;
            output.sync_all()?;
            drop(output);
            self.check(lib)?;
            ensure!(workfile::directory_id(&dir)? == directory, "Audio folder changed");
            workfile::publish_new(&staged, &target)
        })();
        if result.is_err()
            && self.check(lib).is_ok()
            && workfile::directory_id(&dir).is_ok_and(|id| id == directory)
        {
            let _ = fs::remove_file(staged);
        }
        result?;
        Ok(format!("audio/{name}"))
    }
}

fn validate(kind: Kind, ext: &str, bytes: &[u8]) -> Result<()> {
    let header = match ext {
        "wav" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
        "ogg" => bytes.starts_with(b"OggS"),
        "m4a" => bytes.get(4..8) == Some(b"ftyp"),
        "mp3" => bytes.starts_with(b"ID3") || matches!(bytes, [255, b, ..] if b & 0xe0 == 0xe0),
        _ => false,
    };
    ensure!(header, tr("下载内容与音频格式不符", "Downloaded data does not match the audio format"));
    let source = Decoder::builder()
        .with_byte_len(bytes.len() as u64)
        .with_data(Cursor::new(bytes.to_owned()))
        .build()?;
    decode::check_format(&source)?;
    let (rate, channels) = (source.sample_rate(), source.channels());
    let limit = match kind {
        Kind::Effect => decode::effect_limit(rate, channels),
        Kind::Music => (rate as usize * channels as usize * 600).min(57_600_000),
    };
    let mut count: usize = 0;
    for sample in source.take(limit + 1) {
        ensure!(sample.is_finite(), "Invalid audio samples");
        count += 1;
    }
    ensure!(
        count <= limit,
        if kind == Kind::Effect {
            tr(
                "音效超出 5 秒或采样上限，请裁剪后重试",
                "Effect exceeds the 5s or sample limit. Trim and retry.",
            )
        } else {
            tr("配乐过长，请缩短后重试", "Music is too long. Trim and retry.")
        }
    );
    ensure!(count > 0 && count.is_multiple_of(channels as usize), "Invalid audio frames");
    Ok(())
}

fn receive(lib: &Library, dest: &Destination, kind: Kind, run: &Path, reply: &str) -> Result<Value> {
    let ext = match reply.trim() {
        v @ ("wav" | "mp3" | "m4a" | "ogg") => v,
        "closed" => bail!(tr("Flow 窗口已关闭，未导入音频", "Flow closed without an audio download")),
        "expired" => bail!(tr("Flow 等待超时，未导入音频", "Flow timed out without an audio download")),
        "format" => bail!(tr(
            "请在 Flow 下载单个 WAV、MP3、M4A 或 OGG 文件",
            "Download one WAV, MP3, M4A or OGG file from Flow"
        )),
        "size" => bail!(tr("音频文件超过 64 MiB", "Audio exceeds 64 MiB")),
        _ => bail!(tr(
            "无法完成 Flow 任务，请检查 Chrome、登录状态和网络",
            "Flow failed. Check Chrome, sign-in and the network."
        )),
    };
    let path = run.join(format!("result.{ext}"));
    let info = path.symlink_metadata()?;
    ensure!(info.is_file() && (1..=MAX_FILE).contains(&info.len()), "Invalid Flow download");
    let mut bytes = Vec::with_capacity(info.len() as usize);
    fs::File::open(&path)?.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == info.len(), "Flow download changed");
    validate(kind, ext, &bytes)?;
    let file = dest.save(lib, kind, ext, &bytes)?;
    let key = Path::new(&file).file_stem().and_then(|name| name.to_str()).context("Audio key")?;
    Ok(json!({"provider":FLOW, "file":file,"key":key,"kind":if kind==Kind::Effect {"sfx"} else {"music"}}))
}

pub fn generate(lib: &Library, kind: Kind, prompt: &str) -> Result<Value> {
    ensure!(Settings::load()?.enabled(FLOW), tr("Google Flow 已停用", "Google Flow is disabled"));
    ensure!(
        !prompt.trim().is_empty() && prompt.chars().count() <= 1500,
        tr("请输入 1–1500 字的音频描述", "Enter 1–1500 characters for the audio brief")
    );
    let dest = Destination::capture(lib)?;
    let node = tools::find_bin("node");
    let flow = tools::support().join("Flow");
    ensure!(
        node.is_absolute()
            && tools::executable(&node)
            && flow.join("node_modules/playwright-core/package.json").is_file(),
        tr(
            "请先安装 Node.js 20+、Chrome 和工作室的 Flow 网页组件",
            "Install Node.js 20+, Chrome and the Station Cat Flow browser component first"
        )
    );
    let flow = workfile::canonical(&flow)?;
    let lock =
        fs::OpenOptions::new().create(true).truncate(false).write(true).open(flow.join("active.lock"))?;
    lock.try_lock().context(tr(
        "已有 Flow 任务，请先完成或关闭窗口",
        "Finish the current Flow task or close its window first",
    ))?;
    let runs = tools::support().join("Runs");
    fs::create_dir_all(&runs)?;
    let run = runs.join(stamp());
    fs::create_dir(&run)?;
    let mut cmd = Command::new(node);
    cmd.args(["-e", include_str!("../../scripts/flow-audio.cjs"), "--", "station-cat-flow"])
        .arg(flow)
        .arg(std::process::id().to_string())
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH");
    let input = json!({"effect":kind==Kind::Effect,"brief":prompt.trim(),"english":crate::i18n::english()});
    let reply = tools::invoke(cmd, &run, input.to_string(), None, None, true)?;
    receive(lib, &dest, kind, &run, &reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::tests::wave;
    use std::path::PathBuf;

    struct Run(PathBuf);
    impl Run {
        fn setup() -> Result<(Self, Library)> {
            let run = Self(std::env::temp_dir().join(format!("flow-{}", stamp())));
            fs::create_dir(&run.0)?;
            let lib = Library::open(&run.0.join("game"), false)?;
            Ok((run, lib))
        }
    }
    impl Drop for Run {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn import_by_key_preserves_existing_files() -> Result<()> {
        let (run, lib) = Run::setup()?;
        let wave = wave(0, 2400);
        fs::write(run.0.join("result.wav"), &wave)?;
        let dest = Destination::capture(&lib)?;
        let bgm = receive(&lib, &dest, Kind::Music, &run.0, "wav\n")?;
        assert_eq!(bgm["file"], "audio/bgm-001.wav");
        assert_eq!(bgm["key"], "bgm-001");
        let dest = Destination::capture(&lib)?;
        let pulse = include_bytes!("pulse.m4a");
        fs::write(run.0.join("result.m4a"), pulse)?;
        fs::write(lib.0.join("audio/SFX-001.WAV"), &wave)?;
        let sfx = receive(&lib, &dest, Kind::Effect, &run.0, "m4a")?;
        assert_eq!(sfx["file"], "audio/sfx-002.m4a");
        let bank = Bank::discover(&lib)?;
        assert_eq!(bank.read("SFX-001")?, wave);
        assert_eq!(bank.read("sfx-002")?, pulse);
        assert_eq!(bank.read("bgm-001")?, wave);
        assert!(bank.can_add(MAX_FILE + 1).is_err());
        Ok(())
    }

    #[test]
    fn canceled_invalid_or_too_long_keeps_the_bank_untouched() -> Result<()> {
        let (run, lib) = Run::setup()?;
        let dest = Destination::capture(&lib)?;
        let path = run.0.join("result.wav");
        let check = |reply| receive(&lib, &dest, Kind::Effect, &run.0, reply);
        fs::write(&path, wave(0, 120001))?;
        for reply in ["wav", "closed", "expired", "format", "size", "failed", "../wav", "wav\nmp3"] {
            assert!(check(reply).is_err(), "{reply}");
        }
        validate(Kind::Music, "wav", &fs::read(&path)?)?;
        validate(Kind::Effect, "wav", &wave(0, 120000))?;
        assert!(validate(Kind::Music, "ogg", &wave(0, 120)).is_err());
        fs::write(&path, b"RIFF0000WAVE...")?;
        assert!(check("wav").is_err());
        assert!(!lib.0.join("audio").exists());
        Ok(())
    }

    #[test]
    fn refuse_replacement_during_browser_job() -> Result<()> {
        let (run, lib) = Run::setup()?;
        let dir = lib.0.join("audio");
        fs::create_dir(&dir)?;
        let dest = Destination::capture(&lib)?;
        fs::rename(&dir, run.0.join("old-audio"))?;
        fs::create_dir(&dir)?;
        let check = || dest.save(&lib, Kind::Music, "wav", &wave(0, 20));
        assert!(check().is_err());
        assert_eq!(fs::read_dir(&dir)?.count(), 0);
        fs::rename(&lib.0, run.0.join("old-game"))?;
        fs::create_dir(&lib.0)?;
        assert!(check().is_err());
        assert_eq!(fs::read_dir(&lib.0)?.count(), 0);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn reject_linked_downloads_and_audio_folders() -> Result<()> {
        use std::os::unix::fs::symlink;
        let (run, lib) = Run::setup()?;
        let dest = Destination::capture(&lib)?;
        let source = run.0.join("fixture.wav");
        fs::write(&source, wave(0, 100))?;
        symlink(source, run.0.join("result.wav"))?;
        assert!(receive(&lib, &dest, Kind::Effect, &run.0, "wav").is_err());
        symlink(&run.0, lib.0.join("audio"))?;
        assert!(Destination::capture(&lib).is_err());
        assert!(dest.save(&lib, Kind::Effect, "wav", &wave(0, 100)).is_err());
        assert!(!run.0.join("sfx-001.wav").exists());
        Ok(())
    }
}
