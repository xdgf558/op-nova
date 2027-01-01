//! Script runtime services. A project can address a named string in its own
//! store. No path or directory operations cross the QuickJS boundary.
use crate::{library, workfile};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Identity {
    project_id: String,
    save_version: u32,
}

impl From<&workfile::Manifest> for Identity {
    fn from(meta: &workfile::Manifest) -> Self {
        Self { project_id: meta.project_id.clone(), save_version: meta.save_version }
    }
}

#[derive(Clone, Default)]
pub enum Profile {
    // Inspection, dimension detection, smoke runs and captures have no access
    // to the player's state, even when the very first frame tries to save.
    #[default]
    Probe,
    Legacy,
    // Explicit retry after a save conflict, without a disk identity.
    Session(Option<String>),
    Preview(Identity),
    Release(Identity),
}

impl Profile {
    pub fn playback(identity: Option<Identity>, release: bool, dry_run: bool) -> Self {
        if dry_run {
            return Self::Probe;
        }
        match identity {
            None => Self::Legacy,
            Some(id) if release => Self::Release(id),
            Some(id) => Self::Preview(id),
        }
    }
    pub(crate) fn identity(&self) -> Option<&Identity> {
        match self {
            Self::Preview(id) | Self::Release(id) => Some(id),
            _ => None,
        }
    }
    fn mode(&self) -> &'static str {
        match self {
            Self::Probe => "probe",
            Self::Legacy => "legacy",
            Self::Session(_) => "session",
            Self::Preview(_) => "preview",
            Self::Release(_) => "release",
        }
    }
    pub fn capabilities(&self, store: &Store, audio: bool) -> serde_json::Value {
        let mut caps = serde_json::json!({
            "apiVersion":1,"host":"native","mode":self.mode(),
            "saveVersion":self.identity().map_or(0,|id|id.save_version),
            "persistentSaves":store.disk.is_some(),"finish":true,"audio":audio,
            "station":false,"clipboard":false,"touch":false
        });
        if let Self::Session(Some(language)) = self {
            caps["sessionLanguage"] = serde_json::json!(language);
        }
        caps
    }
}

type Slots = BTreeMap<String, String>;
const SLOT_LIMIT: usize = 64;
const TOTAL_LIMIT: usize = 1024 * 1024;
fn valid(key: &str, value: &str) -> bool {
    (1..=128).contains(&key.len()) && !key.trim().is_empty() && value.len() <= 256 * 1024
}

// The file name is derived exclusively from validated runtime metadata. Hashing
// also keeps case-sensitive project IDs distinct on case-insensitive volumes.
struct Disk {
    dir: PathBuf,
    directory_id: String,
    file: PathBuf,
    expected: Option<String>,
}
impl Disk {
    fn open(root: &Path, mode: &str, id: &Identity) -> Result<(Self, Slots)> {
        ensure!(workfile::identifier(&id.project_id) && id.save_version > 0, "Invalid save identity");
        let dir = root.join("saves");
        fs::create_dir_all(&dir)?;
        let directory_id = workfile::directory_id(&dir)?;
        let key = format!("{}:{mode}:v{}", id.project_id, id.save_version);
        let file = dir.join(format!("{}.json", workfile::digest(key.as_bytes())));
        let raw = Self::read(&file)?;
        let slots: Slots = match &raw {
            None => Slots::new(),
            Some(bytes) => serde_json::from_slice(bytes)?,
        };
        ensure!(slots.len() <= SLOT_LIMIT && slots.iter().all(|(k, v)| valid(k, v)), "Invalid save data");
        Ok((Self { dir, directory_id, file, expected: raw.as_deref().map(workfile::digest) }, slots))
    }
    fn read(path: &Path) -> Result<Option<Vec<u8>>> {
        if !workfile::present(path)? {
            return Ok(None);
        }
        let meta = path.symlink_metadata()?;
        ensure!(meta.is_file() && meta.len() <= TOTAL_LIMIT as u64, "Invalid save file");
        let mut bytes = vec![];
        fs::File::open(path)?.take(TOTAL_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= TOTAL_LIMIT, "Save too large");
        Ok(Some(bytes))
    }
    fn write(&mut self, data: &[u8]) -> Result<()> {
        ensure!(workfile::directory_id(&self.dir)? == self.directory_id, "Save directory changed");
        let path = self.file.with_extension("lock");
        if workfile::present(&path)? {
            ensure!(path.symlink_metadata()?.is_file(), "Invalid save lock")
        }
        let lock = fs::OpenOptions::new().create(true).write(true).truncate(false).open(path)?;
        lock.try_lock()?;
        ensure!(workfile::directory_id(&self.dir)? == self.directory_id, "Save directory changed");
        let latest = Self::read(&self.file)?.as_deref().map(workfile::digest);
        ensure!(self.expected == latest, "Another session changed this save");
        let next = workfile::digest(data);
        if latest.as_ref() != Some(&next) {
            library::atomic(&self.file, data)?;
        }
        self.expected = Some(next);
        Ok(())
    }
}

pub struct Store {
    disk: Option<Disk>,
    slots: Slots,
    memory_only: bool,
    since: Instant,
    writes: u32,
}
impl Store {
    pub fn new(profile: &Profile, root: &Path) -> Self {
        let opened = profile.identity().and_then(|id| Disk::open(root, profile.mode(), id).ok());
        let (disk, slots) = opened.map_or_else(|| (None, Slots::new()), |(d, s)| (Some(d), s));
        Self { disk, slots, memory_only: profile.identity().is_none(), since: Instant::now(), writes: 0 }
    }
    pub fn load(&self, key: &str) -> Option<String> {
        self.slots.get(key).cloned()
    }
    pub fn save(&mut self, key: String, value: String) -> bool {
        if !valid(&key, &value) || !self.slots.contains_key(&key) && self.slots.len() >= SLOT_LIMIT {
            return false;
        }
        if self.since.elapsed() >= Duration::from_secs(1) {
            self.since = Instant::now();
            self.writes = 0;
        }
        // Keep a bad script from turning a frame into thousands of fsyncs.
        if self.writes >= 16 {
            return false;
        }
        self.writes += 1;
        let old = self.slots.insert(key.clone(), value);
        let data = serde_json::to_vec(&self.slots).expect("string map");
        if data.len() > TOTAL_LIMIT {
            if let Some(v) = old {
                self.slots.insert(key, v);
            } else {
                self.slots.remove(&key);
            }
            return false;
        }
        // Even if persistence fails the current session can keep playing.
        // The caller receives false, and damaged or newer bytes stay untouched.
        self.memory_only || self.disk.as_mut().is_some_and(|d| d.write(&data).is_ok())
    }
}
