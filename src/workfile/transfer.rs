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
    let mut game = plan.as_ref().and_then(|p| p.game.clone());
    let mut superseded = BTreeMap::new();
    for (i, file) in [battle::DRAFT, battle::LIVE].into_iter().enumerate() {
        if present(&lib.0.join(file))? && project::superseded(lib, doc.as_ref(), i)? {
            superseded.insert(file.into(), digest(&read(lib, file, 100000)?));
        }
    }
    if game.is_none()
        && let Some(rules) = project::authored(lib)?
    {
        game = Some(Game::Battle { rules: Box::new(rules) });
    }
    let survival = game.is_none()
        && plan.is_none()
        && design::brief(lib)?.trim().is_empty()
        && present(&lib.0.join("survival.json"))?;
    let kind = if survival {
        "survival"
    } else if game.is_none() && !lib.list()?.is_empty() {
        "gallery"
    } else {
        kind(game.as_ref())
    };
    let title = plan
        .as_ref()
        .map(|p| p.title.clone())
        .or_else(|| match &game {
            Some(Game::Battle { rules }) => Some(rules.title.clone()),
            _ => None,
        })
        .unwrap_or_else(|| lib.0.file_name().unwrap_or_default().to_string_lossy().to_string());
    let recognized = has_plan
        || game.is_some()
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
const DIRS: &[&str] = &["scripts", "web", "content", "textures", "models", "audio", "assets", ".forge"];
const ASSETS: &[&str] = &["op", "glb", "gltf", "png", "jpg", "jpeg", "webp", "mp3", "wav", "m4a", "ogg"];

fn selected(relative: &Path, dir: bool) -> bool {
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
    fn walk(root: &Path, rel: &Path, entries: &mut SourceSet) -> Result<()> {
        ensure!(rel.components().count() <= 32, "Project nesting is too deep");
        for e in fs::read_dir(root.join(rel))? {
            let e = e?;
            let path = rel.join(e.file_name());
            let kind = e.file_type()?;
            ensure!(!kind.is_symlink(), "Cannot copy symbolic link {}", path.display());
            if !selected(&path, kind.is_dir()) {
                continue;
            }
            ensure!(
                path.file_name().and_then(|v| v.to_str()).is_some_and(|v| !v.contains(['\\', ':'])),
                "Invalid project filename"
            );
            if kind.is_dir() {
                walk(root, &path, entries)?;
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
    walk(&lib.0, Path::new(""), &mut entries)?;
    Ok(entries)
}

fn destination(dest: &Path) -> Result<PathBuf> {
    let leaf = dest.file_name().context("Choose a new folder")?;
    let parent = dest.parent().context("Missing destination parent")?;
    let parent = canonical(if parent.as_os_str().is_empty() { Path::new(".") } else { parent })?;
    let path = parent.join(leaf);
    ensure!(!present(&path)?, "Destination already exists");
    Ok(path)
}

pub(crate) fn copy_sources(
    src: &Library,
    dest: &Path,
    finish: impl FnOnce(&Library) -> Result<()>,
) -> Result<Library> {
    check_root(src)?;
    let path = destination(dest)?;
    ensure!(!path.starts_with(&src.0), "Choose a destination outside the source project");
    let revisions = project::revisions(src);
    let before = sources(src)?;
    let parent = path.parent().context("Missing destination parent")?;
    let stage = Library(parent.join(format!(".nova-stage-{}", library::stamp())));
    fs::create_dir(&stage.0)?;
    let result = (|| -> Result<()> {
        for name in before.keys() {
            let source = src.0.join(name);
            ensure!(source.symlink_metadata()?.is_file(), "Source changed");
            let out = stage.0.join(name);
            fs::create_dir_all(out.parent().unwrap())?;
            io::copy(&mut fs::File::open(&source)?, &mut fs::File::create_new(&out)?)?;
        }
        ensure!(sources(&stage)? == before, "Copy verification failed");
        fs::create_dir_all(stage.0.join(".forge"))?;
        finish(&stage)?;
        active(&stage)?.context("Missing nova.json")?;
        crate::references::paths(&stage)?;
        ensure!(
            sources(src)? == before && project::revisions(src) == revisions,
            "Source changed during copy"
        );
        ensure!(!present(&path)?, "Destination already exists");
        fs::rename(&stage.0, &path)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&stage.0);
        return Err(e);
    }
    Ok(Library(path))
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

pub(super) fn upgrade(lib: &Library, dest: &Path) -> Result<Library> {
    ensure!(manifest(lib)?.is_none(), "Already a workbench project");
    copy_sources(lib, dest, |copy| {
        let old = legacy(lib)?;
        ensure!(old.recognized, "Not an OP Nova project");
        initialize(copy, old, design::dimension(lib))
    })
}
