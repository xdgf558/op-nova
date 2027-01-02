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

pub(super) const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_BANK: u64 = 256 * 1024 * 1024;

pub struct Bank {
    lib: Library,
    directory: Option<String>,
    pub files: BTreeMap<String, (String, u64)>,
}
impl Bank {
    pub(super) fn can_add(&self, bytes: u64) -> Result<()> {
        ensure!(
            self.files.len() < 256
                && bytes <= MAX_FILE
                && self.files.values().map(|(_, size)| size).sum::<u64>() + bytes <= MAX_BANK,
            crate::i18n::tr(
                "音频库容量不足，单个文件最多 64 MiB，项目最多 256 项、256 MiB",
                "Audio budget exceeded. Limit 64 MiB per file, 256 files and 256 MiB per project."
            )
        );
        Ok(())
    }

    pub(super) fn directory(&self) -> Option<&str> {
        self.directory.as_deref()
    }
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
            bank.files.insert(key.into(), (name.into(), size));
        }
        Ok(bank)
    }
    fn path(&self, file: &str, size: u64) -> Result<PathBuf> {
        self.lib.verify_opened()?;
        let dir = self.lib.0.join("audio");
        ensure!(Some(workfile::directory_id(&dir)?) == self.directory, "Audio folder changed");
        let path = dir.join(file);
        let info = path.symlink_metadata()?;
        ensure!(info.is_file() && info.len() == size, "Audio source changed: {file}");
        Ok(path)
    }
    // Pin each file to its share of the checked bank budget, including when
    // reading directly from the project into an embedded HTML preview.
    pub fn read(&self, key: &str) -> Result<Vec<u8>> {
        let (name, size) = self.files.get(key).context("Unknown audio key")?;
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
        }
        let file = options.open(self.path(name, *size)?)?;
        let info = file.metadata()?;
        ensure!(info.is_file() && info.len() == *size, "Audio source changed: {name}");
        let mut bytes = Vec::with_capacity(*size as usize + 1);
        file.take(size + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 == *size, "Audio source changed: {name}");
        self.path(name, *size)?;
        Ok(bytes)
    }
    pub fn copy_to(&self, resources: &Path) -> Result<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        let dest = resources.join("audio");
        fs::create_dir(&dest)?;
        let mut remaining = MAX_BANK;
        for (key, (name, _)) in &self.files {
            let bytes = self.read(key)?;
            ensure!(bytes.len() as u64 <= remaining, "Audio budget exceeded");
            remaining -= bytes.len() as u64;
            fs::write(dest.join(name), bytes)?;
        }
        Ok(())
    }
}
