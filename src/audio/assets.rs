//! Native and Web script games share the same flat, case-checked audio folder.
//! Only the index can translate an asset key to a file.
use crate::{library::Library, workfile};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_BANK: u64 = 256 * 1024 * 1024;

pub struct Bank {
    lib: Library,
    directory: Option<String>,
    pub files: BTreeMap<String, String>,
}
impl Bank {
    pub fn discover(lib: &Library) -> Result<Self> {
        lib.verify_opened()?;
        let dir = lib.0.join("audio");
        let mut bank = Self { lib: lib.clone(), directory: None, files: BTreeMap::new() };
        if !workfile::present(&dir)? {
            return Ok(bank);
        }
        bank.directory = Some(workfile::directory_id(&dir)?);
        let mut names = HashSet::new();
        let mut remaining = MAX_BANK;
        for file in fs::read_dir(dir)? {
            let file = file?;
            let name = file.file_name();
            let Some(name) = name.to_str().filter(|s| !s.starts_with('.')) else { continue };
            let Some((key, ext)) = name.rsplit_once('.') else { continue };
            if !matches!(ext.to_ascii_lowercase().as_str(), "wav" | "mp3" | "ogg" | "m4a") {
                continue;
            }
            ensure!(file.file_type()?.is_file(), "Expected an ordinary file: audio/{name}");
            ensure!(
                !key.trim().is_empty()
                    && key.len() <= 180
                    && !name.contains(['\\', ':'])
                    && !name.chars().any(char::is_control),
                "Invalid audio file name: {name}"
            );
            ensure!(names.insert(key.to_lowercase()), "Duplicate audio key: {key}");
            let size = file.metadata()?.len();
            ensure!(
                size <= MAX_FILE && size <= remaining && bank.files.len() < 256,
                "Audio budget exceeded at audio/{name}"
            );
            remaining -= size;
            bank.files.insert(key.into(), name.into());
        }
        Ok(bank)
    }
    pub fn path(&self, key: &str) -> Result<PathBuf> {
        let file = self.files.get(key).context("Unknown audio key")?;
        self.lib.verify_opened()?;
        let dir = self.lib.0.join("audio");
        ensure!(Some(workfile::directory_id(&dir)?) == self.directory, "Audio folder changed");
        let path = dir.join(file);
        let info = path.symlink_metadata()?;
        ensure!(info.is_file() && info.len() <= MAX_FILE, "Invalid audio source");
        Ok(path)
    }
    pub(super) fn read(&self, key: &str) -> Result<Vec<u8>> {
        let mut bytes = vec![];
        fs::File::open(self.path(key)?)?.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX_FILE, "Audio source too large");
        Ok(bytes)
    }
    pub fn copy_to(&self, resources: &Path) -> Result<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        let dest = resources.join("audio");
        fs::create_dir(&dest)?;
        let mut remaining = MAX_BANK;
        for (key, name) in &self.files {
            let bytes = self.read(key)?;
            ensure!(bytes.len() as u64 <= remaining, "Audio budget exceeded");
            remaining -= bytes.len() as u64;
            fs::write(dest.join(name), bytes)?;
        }
        Ok(())
    }
}
