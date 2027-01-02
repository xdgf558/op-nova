use crate::i18n::tr;
use crate::samples;
use anyhow::{Context, Result, bail, ensure};
use op_editor_core::model3d::{Model3d, PREFIX, Part};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Entry {
    pub file: String,
    pub name: String,
    pub image: bool,
    pub revision: String,
}
#[derive(Clone)]
pub struct Library(pub PathBuf, Option<Opened>);
/// A newly spawned tool can briefly hold a duplicate descriptor between
/// fork and exec. Closing our copy alone can keep a completed transaction
/// locked until that descriptor is closed. Release at the actual boundary.
pub(crate) struct ProjectLock(fs::File);
impl Drop for ProjectLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[cfg(all(test, unix))]
#[test]
fn build_worker_descriptor_does_not_extend_the_project_transaction() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("nova-lock-{}", stamp()));
    fs::create_dir(&dir)?;
    let lib = Library::at(dir.clone());
    let guard = lib.try_project_lock()?;
    // Simulate the file table a tool inherits at spawn without depending
    // on scheduler timing. Contention must still fail immediately.
    let inherited = guard.0.try_clone()?;
    assert!(lib.try_project_lock().is_err());
    drop(guard);
    let current = lib.try_project_lock()?;
    drop(inherited);
    assert!(lib.try_project_lock().is_err());
    drop(current);
    fs::remove_file(dir.join(".forge.lock"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
/// Editor jobs clone their Library, so a job cannot silently adopt the identity
/// of a replacement project when reloading the design or acquiring a write lock.
#[derive(Clone)]
struct Opened {
    directory: String,
    project_id: String,
}
pub fn stamp() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static ID: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        UNIX_EPOCH.elapsed().unwrap().as_micros(),
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    )
}
// Resolve each data directory independently. A user can have projects under
// one name and settings under another. Never copy, merge or move either.
pub(crate) fn data_dir(parent: &Path, child: &str) -> PathBuf {
    let current = parent.join(crate::STUDIO_NAME).join(child);
    if current.exists() {
        return current;
    }
    ["OP Nova", "OP Forge"]
        .into_iter()
        .map(|name| parent.join(name).join(child))
        .find(|path| path.is_dir())
        .unwrap_or(current)
}
pub fn default_dir() -> PathBuf {
    data_dir(&home().join("Documents"), "设计实验室")
}
pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
pub fn doc(spec: &Model3d, name: &str) -> Result<Vec<u8>> {
    let raw = spec.encode().map_err(anyhow::Error::msg)?;
    Ok(serde_json::to_vec_pretty(&json!({"version":"0.9.4","children":[{
        "type":"rectangle","id":"n1","name":name,"explain":raw,
        "x":0,"y":0,"width":600,"height":600,"children":[]
    }],"editorMeta":{"activePageIndex":0,"preserveAuthoredGeometry":false}}))?)
}
pub fn read_op(bytes: &[u8]) -> Result<Model3d> {
    fn find(v: &Value) -> Option<&str> {
        v.get("explain").and_then(Value::as_str).and_then(|s| s.strip_prefix(PREFIX)).or_else(|| {
            ["pages", "children"].iter().find_map(|k| v.get(k)?.as_array()?.iter().find_map(find))
        })
    }
    let root: Value = serde_json::from_slice(bytes)?;
    Model3d::parse(find(&root).context(tr("没有 OP Studio 3D 图层", "No OP Studio 3D layer"))?)
        .map_err(anyhow::Error::msg)
}
pub fn change_part(m: &mut Model3d, part: &str, patch: &Value) -> Result<()> {
    let index = m.parts.iter().position(|p| p.id == part).context(tr("找不到部件", "Part not found"))?;
    let old = &m.parts[index];
    ensure!(!old.locked, tr("部件已锁定", "Part locked"));
    let mut v = serde_json::to_value(old)?;
    for (k, x) in patch.as_object().context(tr("需要 JSON 对象", "Expected a JSON object"))? {
        ensure!(
            matches!(
                k.as_str(),
                "at" | "size"
                    | "rotate"
                    | "color"
                    | "roughness"
                    | "metallic"
                    | "hidden"
                    | "emission"
                    | "clearcoat"
                    | "opacity"
            ),
            tr_format!("未知属性 {k}", "Unknown property: {k}")
        );
        v[k] = x.clone()
    }
    let mut test = m.clone();
    test.parts[index] = serde_json::from_value::<Part>(v)?;
    test.active = index;
    test.validate().map_err(anyhow::Error::msg)?;
    ensure!(
        test.parts.iter().any(|p| !p.hidden && p.opacity > 0.),
        tr("请保留可见部件", "Keep at least one part visible")
    );
    *m = test;
    Ok(())
}
pub fn check(file: &str) -> Result<()> {
    ensure!(
        !file.starts_with('.')
            && !file.contains(['/', '\\', '\0'])
            && !file.trim().is_empty()
            && file.len() < 215,
        tr("无效文件名", "Invalid filename")
    );
    Ok(())
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    atomic_write(path, |file| Ok(file.write_all(data)?))
}
pub fn atomic_write(path: &Path, write: impl FnOnce(&mut fs::File) -> Result<()>) -> Result<()> {
    let tmp = path.with_file_name(format!(".forge-{}", stamp()));
    let mut f = fs::File::create_new(&tmp)?;
    let result = write(&mut f).and_then(|_| Ok(f.sync_all()?));
    drop(f);
    let result = result.and_then(|_| Ok(fs::rename(&tmp, path)?));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub(crate) fn validate_image(data: &[u8]) -> Result<&'static str> {
    let ext = match image::guess_format(data)? {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::WebP => "webp",
        _ => bail!(tr("仅支持 PNG / JPEG / WebP", "Use PNG, JPEG or WebP")),
    };
    jian_ui::scene3d::decode_texture(data).map_err(anyhow::Error::msg)?;
    Ok(ext)
}
impl Library {
    pub fn at(path: PathBuf) -> Self {
        Self(path, None)
    }
    pub(crate) fn bind(&mut self, folder: &str, id: &str) -> Result<()> {
        self.verify_opened()?;
        crate::workfile::verify_identity(self, folder, Some(id))?;
        self.1 = Some(Opened { directory: folder.into(), project_id: id.into() });
        Ok(())
    }
    pub(crate) fn project_id(&self) -> Option<&str> {
        self.1.as_ref().map(|opened| opened.project_id.as_str())
    }
    pub(crate) fn verify_opened(&self) -> Result<()> {
        if let Some(opened) = &self.1 {
            crate::workfile::verify_identity(self, &opened.directory, Some(&opened.project_id))?;
        }
        Ok(())
    }
    pub fn open(dir: &Path, seed: bool) -> Result<Self> {
        fs::create_dir_all(dir)?;
        Self::open_dir(dir, seed, None)
    }
    pub fn existing(dir: &Path, folder: &str, id: Option<&str>) -> Result<Self> {
        Self::open_dir(dir, false, Some((folder, id)))
    }
    fn open_dir(dir: &Path, seed: bool, expected: Option<(&str, Option<&str>)>) -> Result<Self> {
        #[cfg(windows)]
        let lib = Self::at(dunce::canonicalize(dir)?);
        #[cfg(not(windows))]
        let lib = Self::at(dir.canonicalize()?);
        let mut lib = lib;
        crate::workfile::check_root(&lib)?;
        if crate::workfile::present(&lib.0.join("nova.json"))? {
            // CLI and long-lived MCP sessions must pin the same identity as
            // the desktop. A backup can have the same ID at a different inode.
            let directory = crate::workfile::directory_id(&lib.0)?;
            let active = crate::workfile::active(&lib)?.context("Project changed during open")?;
            lib.bind(&directory, &active.meta.project_id)?;
        }
        let _lock = if let Some((folder, id)) = expected {
            ensure!(lib.0 == dir, "Project path changed");
            lib.lock_current(folder, id)?
        } else {
            lib.lock()?
        };
        if !lib.0.join(".forge").exists() {
            if seed && !lib.0.join("nova.json").exists() && lib.list()?.is_empty() {
                for (name, model) in [
                    (tr("01-探索者 EX-07", "01-Explorer EX-07"), samples::probe()),
                    (tr("03-光学相机", "03-Camera"), samples::camera()),
                    (tr("04-量子能芯", "04-Quantum Core"), samples::reactor()),
                    (tr("06-轨道中继站", "06-Orbital Relay"), samples::satellite()),
                ] {
                    atomic(&lib.0.join(format!("{name}.op")), &doc(&model, name)?)?;
                }
                atomic(
                    &lib.0.join(tr("02-高山观测站.png", "02-Alpine Station.png")),
                    include_bytes!("../assets/alpine.png"),
                )?;
                atomic(
                    &lib.0.join(tr("05-云海晨光.png", "05-Cloud Sunrise.png")),
                    include_bytes!("../assets/clouds.png"),
                )?;
            }
            fs::create_dir_all(lib.0.join(".forge"))?;
        }
        lib.verify_opened()?;
        Ok(lib)
    }
    fn lock_file(&self) -> Result<fs::File> {
        Ok(fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.0.join(".forge.lock"))?)
    }
    pub(crate) fn try_project_lock(&self) -> Result<ProjectLock> {
        let f = self.lock_file()?;
        f.try_lock().context(tr("工程正被占用，请稍后重试", "Project busy. Try again."))?;
        Ok(ProjectLock(f))
    }
    pub(crate) fn lock_current(&self, folder: &str, id: Option<&str>) -> Result<ProjectLock> {
        // Never stall the project center on another editor. The lock may
        // belong to an earlier folder at this path, so verify on both sides.
        crate::workfile::verify_identity(self, folder, id)?;
        let guard = self.try_project_lock()?;
        crate::workfile::verify_identity(self, folder, id)?;
        Ok(guard)
    }
    pub(crate) fn lock(&self) -> Result<ProjectLock> {
        if let Some(opened) = &self.1 {
            return self.lock_current(&opened.directory, Some(&opened.project_id));
        }
        let f = self.lock_file()?;
        f.lock()?;
        let guard = ProjectLock(f);
        crate::workfile::history::ensure_ready(self)?;
        Ok(guard)
    }
    pub fn path(&self, file: &str) -> Result<PathBuf> {
        check(file)?;
        let path = self.0.join(file);
        ensure!(
            path.is_file() && !path.is_symlink() && path.metadata()?.len() <= 64 * 1024 * 1024,
            tr("文件不存在或超过 64 MiB", "File missing or larger than 64 MiB")
        );
        Ok(path)
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut out = vec![];
        for f in fs::read_dir(&self.0)? {
            let f = f?;
            let path = f.path();
            let file = f.file_name().to_string_lossy().to_string();
            if check(&file).is_err() || !f.file_type()?.is_file() {
                continue;
            }
            let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("").to_lowercase();
            if !matches!(ext.as_str(), "op" | "glb" | "gltf" | "jpg" | "jpeg" | "png" | "webp") {
                continue;
            }
            let stem = path.file_stem().unwrap().to_string_lossy();
            let name = stem
                .split_once('-')
                .filter(|(a, _)| a.chars().all(|c| c.is_ascii_digit()))
                .map(|(_, b)| b)
                .unwrap_or(&stem)
                .to_owned();
            out.push(Entry {
                file,
                name,
                image: !matches!(ext.as_str(), "op" | "glb" | "gltf"),
                revision: f.metadata()?.modified()?.duration_since(UNIX_EPOCH)?.as_nanos().to_string(),
            });
        }
        out.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(out)
    }
    pub fn add(&self, name: &str, ext: &str, bytes: &[u8]) -> Result<String> {
        check(name)?;
        let _lock = self.lock()?;
        self.store_asset(name, ext, bytes)
    }
    fn store_asset(&self, name: &str, ext: &str, bytes: &[u8]) -> Result<String> {
        let mut file = format!("{name}.{ext}");
        check(&file)?;
        if self.0.join(&file).symlink_metadata().is_ok() {
            file = format!("{name}-{}.{ext}", stamp())
        }
        check(&file)?;
        if file.contains(':') && crate::workfile::present(&self.0.join("nova.json"))? {
            bail!(tr("素材名不能含冒号", "Resource names cannot contain a colon"));
        }
        atomic(&self.0.join(&file), bytes)?;
        Ok(file)
    }
    pub fn add_model(&self, name: &str, m: &Model3d) -> Result<String> {
        self.add(name, "op", &doc(m, name)?)
    }
    pub fn import(&self, path: &Path, name: Option<&str>) -> Result<String> {
        ensure!(
            path.is_file() && path.metadata()?.len() <= 64 * 1024 * 1024,
            tr("请选择 64 MiB 以内的文件", "Choose a file up to 64 MiB")
        );
        let bytes = fs::read(path)?;
        let n =
            name.or_else(|| path.file_stem()?.to_str()).context(tr("没有素材名", "Missing asset name"))?;
        check(n)?;
        let (ext, bytes) =
            match path.extension().and_then(|v| v.to_str()).unwrap_or("").to_lowercase().as_str() {
                "op" => ("op".to_string(), doc(&read_op(&bytes)?, n)?),
                ext @ ("glb" | "gltf") => {
                    crate::imported::load(&bytes)?;
                    (ext.to_owned(), bytes)
                }
                _ => (validate_image(&bytes)?.to_owned(), bytes),
            };
        let _lock = self.lock()?;
        self.store_asset(n, &ext, &bytes)
    }
    pub fn model(&self, file: &str) -> Result<Model3d> {
        read_op(&fs::read(self.path(file)?)?)
    }
    pub fn replace(&self, file: &str, old: &Model3d, m: &Model3d) -> Result<()> {
        let _lock = self.lock()?;
        let path = self.path(file)?;
        let bytes = fs::read(&path)?;
        ensure!(
            &read_op(&bytes)? == old,
            tr("外部已更新，请重新选择素材", "Asset changed on disk. Select it again.")
        );
        let mut root: Value = serde_json::from_slice(&bytes)?;
        fn update(v: &mut Value, raw: &str) -> bool {
            if v.get("explain").and_then(Value::as_str).is_some_and(|s| s.starts_with(PREFIX)) {
                v["explain"] = json!(raw);
                return true;
            }
            for k in ["pages", "children"] {
                if v.get_mut(k)
                    .and_then(Value::as_array_mut)
                    .is_some_and(|a| a.iter_mut().any(|v| update(v, raw)))
                {
                    return true;
                }
            }
            false
        }
        ensure!(
            update(&mut root, &m.encode().map_err(anyhow::Error::msg)?),
            tr("无模型节点", "No model node")
        );
        atomic(&self.0.join(".forge").join(format!("{}-{file}", stamp())), &bytes)?;
        atomic(&path, &serde_json::to_vec_pretty(&root)?)
    }
    pub fn export(&self, file: &str) -> Result<PathBuf> {
        let src = self.path(file)?;
        let dir = self.0.join("Exports");
        fs::create_dir_all(&dir)?;
        let stem = src.file_stem().unwrap().to_string_lossy();
        let (ext, data) = if file.to_lowercase().ends_with(".op") {
            ("glb", op_editor_ui::glb_export::encode(&self.model(file)?).map_err(anyhow::Error::msg)?)
        } else {
            (src.extension().unwrap().to_str().unwrap(), fs::read(&src)?)
        };
        let path = dir.join(format!("{stem}-{}.{ext}", stamp()));
        atomic(&path, &data)?;
        Ok(path)
    }
}
