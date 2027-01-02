//! Verified source-only transfers. Never copy builds, VCS metadata, credentials,
//! provider logs, deleted revisions or a project lock into another project.
use super::*;
use crate::project;

pub(super) struct Legacy {
    pub(super) recognized: bool,
    pub(super) stale: bool,
    pub(super) title: String,
    pub(super) kind: &'static str,
    plan: Option<Plan>,
    game: Option<Game>,
    superseded: BTreeMap<String, String>,
}

impl Legacy {
    // A built-in game can use the normal entry writer directly, with no
    // duplicate copy of the script in an artificial design draft.
    pub(super) fn template(title: String, game: Game) -> Self {
        Self {
            recognized: true,
            stale: false,
            title,
            kind: kind(Some(&game)),
            plan: None,
            game: Some(game),
            superseded: BTreeMap::new(),
        }
    }
}

pub(super) fn legacy(lib: &Library) -> Result<Legacy> {
    let has_plan = present(&lib.0.join("plan.json"))?;
    let doc = project::document(lib)?;
    let plan = doc
        .as_ref()
        .map(|doc| -> Result<Plan> {
            let p: Plan = serde_json::from_value(doc["plan"].clone()).context("plan.json")?;
            p.validate()?;
            Ok(p)
        })
        .transpose()?;
    let stale = has_plan && doc.is_none();
    let game = plan.as_ref().and_then(|p| p.game.clone());
    let mut superseded = BTreeMap::new();
    for (i, file) in [battle::DRAFT, battle::LIVE].into_iter().enumerate() {
        if present(&lib.0.join(file))? && project::superseded(lib, doc.as_ref(), i)? {
            superseded.insert(file.into(), digest(&read(lib, file, 100000)?));
        }
    }
    // A standalone battle is authored by the lab. Embedding its rules would
    // enable plan-based art substitution and change intentionally empty slots.
    let standalone = if game.is_none() { project::authored(lib)? } else { None };
    let survival = game.is_none()
        && standalone.is_none()
        && plan.is_none()
        && design::brief(lib)?.trim().is_empty()
        && present(&lib.0.join("survival.json"))?;
    let kind = if standalone.is_some() {
        "battle"
    } else if survival {
        "survival"
    } else if game.is_none() && !lib.list()?.is_empty() {
        "gallery"
    } else {
        kind(game.as_ref())
    };
    let title = plan
        .as_ref()
        .map(|p| p.title.clone())
        .or_else(|| standalone.as_ref().map(|r| r.title.clone()))
        .unwrap_or_else(|| lib.0.file_name().unwrap_or_default().to_string_lossy().to_string());
    let recognized = has_plan
        || game.is_some()
        || standalone.is_some()
        || survival
        || lib.0.join(".forge").is_dir()
        || lib.0.join(design::BRIEF).is_file()
        || !lib.list()?.is_empty();
    Ok(Legacy { recognized, stale, title, kind, plan, game, superseded })
}

const ROOT_FILES: &[&str] = &[
    FILE,
    ENTRY,
    "plan.json",
    "web.json",
    "dimension.txt",
    design::BRIEF,
    battle::DRAFT,
    battle::LIVE,
    "survival.json",
];
const DIRS: &[&str] =
    &["scripts", "src", "web", "content", "textures", "models", "audio", "assets", ".forge"];
const ASSETS: &[&str] = &["op", "glb", "gltf", "png", "jpg", "jpeg", "webp", "mp3", "wav", "m4a", "ogg"];

// Normalize reserved names only when the source volume resolves that spelling.
// Two distinct names for the same slot must never silently shadow one another.
fn canonical_child(root: &Path, rel: &Path, name: &std::ffi::OsStr) -> Result<PathBuf> {
    let leaf = name.to_str().context("Project filenames must be UTF-8")?;
    let names = if rel.as_os_str().is_empty() {
        ROOT_FILES.iter().chain(DIRS).copied().collect::<Vec<_>>()
    } else if rel == Path::new("scripts") {
        vec!["main.js"]
    } else if rel == Path::new(".forge") {
        vec!["references"]
    } else if rel == Path::new(".forge/references") {
        vec!["list.json"]
    } else {
        vec![]
    };
    if let Some(expected) = names.iter().find(|reserved| leaf.eq_ignore_ascii_case(reserved)) {
        let canonical = rel.join(expected);
        ensure!(
            *expected == leaf || present(&root.join(&canonical))?,
            "Check case of {} (expected {expected})",
            rel.join(name).display()
        );
        return Ok(canonical);
    }
    Ok(rel.join(name))
}

pub(super) fn selected(relative: &Path, dir: bool) -> bool {
    let Some(leaf) = relative.file_name().and_then(|p| p.to_str()) else { return false };
    if relative == Path::new(".forge") {
        return dir;
    }
    if leaf.starts_with('.')
        || matches!(leaf, "node_modules" | "Builds" | "Exports" | "Releases" | "Reviews")
    {
        return false;
    }
    let ext = relative.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if relative.parent() == Some(Path::new("")) {
        return if dir {
            DIRS.contains(&leaf)
        } else {
            ROOT_FILES.contains(&leaf) || ASSETS.contains(&ext.as_str())
        };
    }
    // Keep modular game scripts (e.g. Starfall Trail) without pulling in
    // build tools, settings or the rest of an arbitrary src directory.
    if relative.starts_with("src") {
        return dir || matches!(ext.as_str(), "js" | "mjs" | "ts" | "css");
    }
    if relative.starts_with(".forge") {
        return relative.starts_with(".forge/references")
            && (dir
                || leaf == "list.json"
                || ext == "jpg"
                || (leaf.starts_with("original.") && crate::references::accepted(relative)));
    }
    dir || ASSETS.contains(&ext.as_str())
        || matches!(
            ext.as_str(),
            "js" | "json"
                | "mjs"
                | "ts"
                | "bin"
                | "txt"
                | "md"
                | "css"
                | "html"
                | "svg"
                | "woff"
                | "woff2"
                | "ttf"
                | "glsl"
                | "wgsl"
        )
}

pub(crate) type SourceSet = BTreeMap<PathBuf, String>;

pub(crate) fn sources(lib: &Library) -> Result<SourceSet> {
    project_sources(lib, true)
}

pub(super) fn project_sources(lib: &Library, include_references: bool) -> Result<SourceSet> {
    fn walk(root: &Path, rel: &Path, entries: &mut SourceSet, include_references: bool) -> Result<()> {
        ensure!(rel.components().count() <= 32, "Project nesting is too deep");
        let mut seen = HashSet::new();
        for e in fs::read_dir(root.join(rel))? {
            let e = e?;
            let path = canonical_child(root, rel, &e.file_name())?;
            ensure!(seen.insert(path.clone()), "Ambiguous path {}", path.display());
            let kind = e.file_type()?;
            ensure!(!kind.is_symlink(), "Cannot copy symbolic link {}", path.display());
            if (!include_references && path.starts_with(".forge")) || !selected(&path, kind.is_dir()) {
                continue;
            }
            ensure!(
                path.file_name().and_then(|v| v.to_str()).is_some_and(|v| !v.contains(['\\', ':'])),
                "Invalid project filename"
            );
            if kind.is_dir() {
                walk(root, &path, entries, include_references)?;
            } else {
                ensure!(kind.is_file(), "Expected ordinary file {}", path.display());
                let mut hash = Sha256::new();
                io::copy(&mut fs::File::open(e.path())?, &mut hash)?;
                entries.insert(path, format!("{:x}", hash.finalize()));
            }
        }
        Ok(())
    }
    let mut entries = BTreeMap::new();
    walk(&lib.0, Path::new(""), &mut entries, include_references)?;
    Ok(entries)
}

pub(super) fn destination(dest: &Path) -> Result<PathBuf> {
    let leaf = dest.file_name().context("Choose a new folder")?;
    let parent = dest.parent().context("Missing destination parent")?;
    let parent = canonical(if parent.as_os_str().is_empty() { Path::new(".") } else { parent })?;
    let path = parent.join(leaf);
    ensure!(!present(&path)?, "Destination already exists");
    Ok(path)
}

// A preceding exists() check cannot protect an empty directory created by a
// second editor between verification and publication.
pub(super) fn publish_new(from: &Path, to: &Path) -> Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let src = CString::new(from.as_os_str().as_bytes())?;
        let dst = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: both NUL-terminated strings live for the duration of the call.
        #[cfg(target_os = "macos")]
        let result = unsafe { libc::renamex_np(src.as_ptr(), dst.as_ptr(), libc::RENAME_EXCL) };
        #[cfg(target_os = "linux")]
        let result = unsafe {
            libc::renameat2(
                libc::AT_FDCWD,
                src.as_ptr(),
                libc::AT_FDCWD,
                dst.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        if result != 0 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide = |p: &Path| -> Result<Vec<u16>> {
            let mut s = p.as_os_str().encode_wide().collect::<Vec<_>>();
            ensure!(!s.contains(&0), "Invalid project path");
            s.push(0);
            Ok(s)
        };
        let src = wide(from)?;
        let dst = wide(to)?;
        // SAFETY: both UTF-16 buffers are NUL-terminated and outlive MoveFileW.
        if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(src.as_ptr(), dst.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    bail!("This platform does not support exclusive project publication")
}

pub(crate) fn copy_sources(
    src: &Library,
    dest: &Path,
    finish: impl FnOnce(&Library) -> Result<()>,
) -> Result<(Library, Value)> {
    // An empty staging directory becomes recognizable when .forge is made.
    // Establish identity from the source, before creating anything.
    ensure!(inspect(src)?["format"] != "unknown", "Not a recognized Station Cat project");
    let path = destination(dest)?;
    ensure!(!path.starts_with(&src.0), "Choose a destination outside the source project");
    let revisions = project::revisions(src);
    let before = sources(src)?;
    let parent = path.parent().context("Missing destination parent")?;
    let stage = Library::at(parent.join(format!(".nova-stage-{}", library::stamp())));
    fs::create_dir(&stage.0)?;
    let result = (|| -> Result<Value> {
        for name in before.keys() {
            let source = src.0.join(name);
            ensure!(source.symlink_metadata()?.is_file(), "Source changed");
            let out = stage.0.join(name);
            fs::create_dir_all(out.parent().unwrap())?;
            let mut from = fs::File::open(&source)?;
            let mut to = fs::File::create_new(&out)?;
            io::copy(&mut from, &mut to)?;
            if [battle::DRAFT, battle::LIVE, design::BRIEF].iter().any(|f| name == Path::new(f)) {
                to.set_modified(from.metadata()?.modified()?)?;
            }
        }
        ensure!(sources(&stage)? == before, "Copy verification failed");
        fs::create_dir_all(stage.0.join(".forge"))?;
        finish(&stage)?;
        // A declared script or content pack can live in an excluded folder.
        // Read the actual references on the staged tree before publishing it.
        crate::portable::has_content(&stage)?;
        let active = active(&stage)?;
        crate::references::paths(&stage)?;
        crate::references::previews(&stage)?;
        if let Some(active) = active {
            if matches!(active.plan.game, None | Some(Game::Battle { .. })) {
                active.battle(&stage, battle::LIVE)?;
            }
        } else {
            // Legacy backups must preserve the original timestamp-based choice.
            ensure!(
                manifest(src)?.is_none()
                    && legacy(&stage)?.recognized
                    && project::authored(src)? == project::authored(&stage)?,
                "Cannot preserve legacy battle revisions"
            );
        }
        // A successful publish is the final fallible operation. Inspect the
        // effective game (including the draft) before it becomes visible.
        let mut report = inspect(&stage)?;
        if report["format"] == "legacy"
            && report["title"].as_str() == stage.0.file_name().and_then(|s| s.to_str())
        {
            report["title"] = json!(path.file_name().unwrap().to_string_lossy());
        }
        report["project"] = serde_json::to_value(&path)?;
        ensure!(
            sources(src)? == before && project::revisions(src) == revisions,
            "Source changed during copy"
        );
        ensure!(!present(&path)?, "Destination already exists");
        publish_new(&stage.0, &path)?;
        Ok(report)
    })();
    match result {
        Ok(report) => Ok((Library::at(path), report)),
        Err(e) => {
            let _ = fs::remove_dir_all(&stage.0);
            Err(e)
        }
    }
}

fn write_new(lib: &Library, file: &str, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let path = lib.0.join(file);
    fs::create_dir_all(path.parent().unwrap())?;
    fs::File::create_new(&path)
        .with_context(|| format!("Already exists or cannot write {file}"))?
        .write_all(data)?;
    Ok(())
}

pub(super) fn initialize(lib: &Library, old: Legacy, dimension: &str) -> Result<()> {
    let mut game = old.game.as_ref().map(serde_json::to_value).transpose()?;
    let web = old.kind == "script" && lib.0.join("web.json").is_file();
    if let Some(value) = game.as_mut()
        && old.kind == "script"
    {
        let code =
            value.as_object_mut().context("Expected script")?.remove("code").context("Missing code")?;
        write_new(lib, SCRIPT, code.as_str().context("Invalid code")?.as_bytes())?;
        value["script"] = json!(SCRIPT);
    }
    let runtime = if old.kind == "survival" {
        "survival"
    } else if web {
        "web"
    } else {
        "auto"
    };
    let mut modules = vec!["assets".to_string()];
    if old.kind != "empty" {
        modules.push(old.kind.to_string());
    }
    if web && crate::portable::has_content(lib)? {
        modules.push("station".into());
    }
    let targets: &[&str] = match old.kind {
        "script" => &["web", "macos", "windows", "linux"],
        "story" | "world" | "survival" => &["macos", "windows", "linux"],
        _ => ALL,
    };
    let meta = Manifest {
        schema_version: SCHEMA,
        project_id: library::stamp(),
        name: old.title.clone(),
        version: "0.1.0".into(),
        engine_version: env!("CARGO_PKG_VERSION").into(),
        dimension: dimension.into(),
        entry: ENTRY.into(),
        runtime: runtime.into(),
        targets: targets.iter().map(|t| (*t).into()).collect(),
        modules,
        save_version: 1,
    };
    meta.validate()?;
    let entry = Entry {
        format: FORMAT.into(),
        title: old.title,
        pitch: old.plan.as_ref().map(|p| p.pitch.clone()).unwrap_or_default(),
        game,
        art: project::art(lib)?,
        brief_hash: if old.stale { String::new() } else { brief_hash(lib)? },
        plan_hash: old.plan.as_ref().map(plan_hash).transpose()?,
        superseded: old.superseded,
    };
    write_new(lib, ENTRY, &serde_json::to_vec_pretty(&entry)?)?;
    write_new(lib, FILE, &serde_json::to_vec_pretty(&meta)?)?;
    Ok(())
}

pub(super) fn upgrade(lib: &Library, dest: &Path) -> Result<(Library, Value)> {
    ensure!(manifest(lib)?.is_none(), "Already a workbench project");
    copy_sources(lib, dest, |copy| {
        let old = legacy(lib)?;
        ensure!(old.recognized, "Not a recognized Station Cat project");
        initialize(copy, old, design::dimension(lib))
    })
}
