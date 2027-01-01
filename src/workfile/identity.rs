use super::*;
use crate::i18n::tr;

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

pub(crate) fn verify_identity(lib: &Library, directory: &str, id: Option<&str>) -> Result<()> {
    ensure!(lib.0.is_dir(), tr("找不到项目，请重新选择目录", "Project missing. Choose the folder again."));
    ensure!(
        canonical(&lib.0)? == lib.0
            && directory_id(&lib.0)? == directory
            && manifest(lib)?.as_ref().map(|m| m.project_id.as_str()) == id
            && (id.is_some() || inspect(lib)?["format"] == "legacy"),
        tr("目录已改变，请重新打开文件夹", "Project changed. Open the folder again.")
    );
    check_root(lib)
}
