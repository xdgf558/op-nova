use crate::{
    i18n::tr,
    library::{Library, atomic},
    tools, workfile,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recent {
    pub path: PathBuf,
    #[serde(default)]
    directory: String,
    pub id: Option<String>,
    pub name: String,
    pub dimension: String,
    pub kind: String,
    pub favorite: bool,
    #[serde(skip)]
    pub missing: bool,
}
// Folder identity also protects legacy projects without a manifest and two
// workbench backups that deliberately share a project ID.
#[cfg(unix)]
pub(crate) fn directory_id(path: &Path) -> Result<String> {
    use std::os::unix::fs::MetadataExt;
    let metadata = path.symlink_metadata()?;
    ensure!(metadata.is_dir(), "Expected a project directory");
    let born = metadata
        .created()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |t| t.as_nanos());
    Ok(format!("{}-{}-{born}", metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
pub(crate) fn directory_id(path: &Path) -> Result<String> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, GetFileInformationByHandle,
    };
    ensure!(path.symlink_metadata()?.is_dir(), "Expected a project directory");
    let file = fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path)?;
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: the file stays open and info points to writable storage of the required size.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: the successful API call initialized every field.
    let info = unsafe { info.assume_init() };
    Ok(format!(
        "{}-{}-{}-{}-{}",
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        info.ftCreationTime.dwHighDateTime,
        info.ftCreationTime.dwLowDateTime
    ))
}

pub(super) fn verify(lib: &Library, directory: &str, id: Option<&str>) -> Result<()> {
    ensure!(lib.0.is_dir(), tr("找不到项目，请重新选择目录", "Project missing. Choose the folder again."));
    ensure!(
        workfile::canonical(&lib.0)? == lib.0
            && directory_id(&lib.0)? == directory
            && workfile::manifest(lib)?.as_ref().map(|m| m.project_id.as_str()) == id
            && (id.is_some() || workfile::inspect(lib)?["format"] == "legacy"),
        tr("目录已改变，请重新打开文件夹", "Project changed. Open the folder again.")
    );
    Ok(())
}

impl Recent {
    pub fn resolve(&self) -> Result<Library> {
        let lib = Library(self.path.clone());
        verify(&lib, &self.directory, self.id.as_deref())?;
        Ok(lib)
    }
    fn capture(lib: &Library) -> Result<Self> {
        let directory = directory_id(&lib.0)?;
        let info = workfile::inspect(lib)?;
        ensure!(info["format"] != "unknown", "Not an OP Nova project");
        let meta = &info["manifest"];
        Ok(Self {
            path: workfile::canonical(&lib.0)?,
            directory,
            id: meta["projectId"].as_str().map(str::to_owned),
            name: meta["name"].as_str().or_else(|| info["title"].as_str()).unwrap_or_default().to_string(),
            dimension: meta["dimension"]
                .as_str()
                .or_else(|| info["dimension"].as_str())
                .unwrap_or_default()
                .to_string(),
            kind: info["kind"].as_str().unwrap_or("empty").to_string(),
            favorite: false,
            missing: false,
        })
    }
}

const FILE: &str = "recent-projects.json";
fn read(root: &Path) -> Result<Vec<Recent>> {
    let path = root.join(FILE);
    if !workfile::present(&path)? {
        return Ok(vec![]);
    }
    let meta = path.symlink_metadata()?;
    ensure!(meta.is_file() && meta.len() <= 1024 * 1024, "Invalid {FILE}");
    let mut rows: Vec<Recent> = serde_json::from_slice(&fs::read(&path)?).context(FILE)?;
    ensure!(rows.len() <= 256 && rows.iter().all(|r| r.path.is_absolute()), "Invalid {FILE}");
    for r in &mut rows {
        r.missing = !r.path.is_dir();
    }
    Ok(rows)
}
pub fn load() -> Result<Vec<Recent>> {
    read(&tools::support())
}

fn change(root: &Path, apply: impl FnOnce(&mut Vec<Recent>) -> Result<()>) -> Result<Vec<Recent>> {
    fs::create_dir_all(root)?;
    let lock_path = root.join("recent-projects.lock");
    ensure!(!lock_path.is_symlink(), "Invalid recent-projects.lock");
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).open(lock_path)?;
    lock.lock()?;
    let mut rows = read(root)?;
    apply(&mut rows)?;
    rows.sort_by_key(|r| !r.favorite);
    let pinned = rows.iter().filter(|r| r.favorite).count();
    ensure!(pinned <= 192, tr("收藏已满，请先取消一项", "Unpin an older favorite first"));
    rows.truncate(pinned + 64);
    let data = serde_json::to_vec_pretty(&rows)?;
    ensure!(data.len() <= 1024 * 1024, "Recent project list too large");
    atomic(&root.join(FILE), &data)?;
    Ok(rows)
}
fn remember(root: &Path, mut item: Recent) -> Result<Vec<Recent>> {
    change(root, |rows| {
        if let Some(pos) = rows.iter().position(|r| r.path == item.path) {
            let previous = rows.remove(pos);
            item.favorite =
                previous.id == item.id && previous.directory == item.directory && previous.favorite;
        }
        rows.insert(0, item);
        Ok(())
    })
}
pub fn record(lib: &Library) -> Result<Vec<Recent>> {
    remember(&tools::support(), Recent::capture(lib)?)
}
pub fn edit(row: &Recent, pin: bool) -> Result<Vec<Recent>> {
    change(&tools::support(), |rows| {
        let index = rows
            .iter()
            .position(|r| r.path == row.path && r.id == row.id && r.directory == row.directory)
            .context(tr(
                "列表已更改，请重新打开项目中心",
                "Reopen the project center to refresh the list",
            ))?;
        if pin {
            rows[index].favorite = !row.favorite;
        } else {
            rows.remove(index);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_list_updates_and_corrupt_history() -> Result<()> {
        let root = std::env::temp_dir().join(format!("recent-{}", crate::library::stamp()));
        let make = |i| Recent {
            path: root.join(format!("project-{i}")),
            id: Some(format!("id-{i}")),
            directory: format!("test-{i}"),
            name: format!("Name {i}"),
            dimension: "3D".into(),
            kind: "empty".into(),
            favorite: i == 0,
            missing: false,
        };
        std::thread::scope(|scope| {
            for i in 0..8 {
                let path = &root;
                let item = make(i);
                scope.spawn(move || {
                    remember(path, item).unwrap();
                });
            }
        });
        let items = read(&root)?;
        assert!(items.len() == 8 && items[0].favorite && items.iter().all(|r| r.missing));
        assert!(remember(&root, make(0))?[0].favorite);
        fs::write(root.join(FILE), b"bad data")?;
        assert!(remember(&root, make(9)).is_err());
        assert_eq!(fs::read(root.join(FILE))?, b"bad data");
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
