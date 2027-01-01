use super::*;
use std::io::Write;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub format: String,
    pub id: String,
    pub created_at: u64,
    pub project_id: String,
    pub version: String,
    pub engine_version: String,
    pub source_hash: String,
    pub kind: String,
    pub target: String,
    pub artifact: String,
    pub bytes: u64,
    pub sha256: String,
    pub files: usize,
    pub signing: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Value>,
}
#[derive(Debug, Default, Serialize)]
pub struct History {
    pub items: Vec<Build>,
    pub unreadable: usize,
}
pub(super) fn root(lib: &Library, create: bool) -> Result<PathBuf> {
    lib.verify_opened()?;
    let root = lib.0.join("Builds");
    if create && !present(&root)? {
        fs::create_dir(&root)?;
    }
    if present(&root)? {
        ensure!(
            root.symlink_metadata()?.is_dir() && canonical(&root)? == root,
            tr("Builds 必须是工程内的普通目录", "Builds must be a local project directory")
        );
    }
    Ok(root)
}
fn leaf(s: &str) -> Result<()> {
    ensure!(
        !s.is_empty()
            && !s.starts_with('.')
            && !s.ends_with(['.', ' '])
            && !s.chars().any(char::is_control)
            && !s.contains(['/', '\\', ':'])
            && Path::new(s).file_name().and_then(|n| n.to_str()) == Some(s),
        "Invalid output name"
    );
    Ok(())
}
fn build_record(lib: &Library, id: &str) -> Result<(Build, PathBuf)> {
    ensure!(identifier(id), "Invalid build id");
    let base = root(lib, false)?.join(id);
    ensure!(base.symlink_metadata()?.is_dir() && canonical(&base)? == base, "Invalid output folder");
    let report = base.join("build.json");
    ensure!(report.symlink_metadata()?.is_file(), "Invalid build record");
    let mut bytes = Vec::new();
    fs::File::open(report)?.take(128 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 128 * 1024, "Build record too large");
    #[derive(Deserialize)]
    struct Envelope {
        build: Build,
    }
    let record = serde_json::from_slice::<Envelope>(&bytes)?.build;
    ensure!(
        record.format == FORMAT_ID
            && record.id == id
            && lib.project_id() == Some(&record.project_id)
            && ALL.contains(&record.target.as_str())
            && id.starts_with(&format!("{}-", record.target))
            && [record.sha256.as_str(), record.source_hash.as_str()]
                .iter()
                .all(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())),
        "Invalid or foreign build record"
    );
    leaf(&record.artifact)?;
    let path = base.join(&record.artifact);
    ensure!(valid_artifact(&record.target, &path), "Unexpected output type");
    lib.verify_opened()?;
    Ok((record, path))
}

pub fn history(lib: &Library) -> Result<History> {
    let lib = pin(lib, None)?;
    let builds = root(&lib, false)?;
    let mut history = History::default();
    if present(&builds)? {
        for entry in fs::read_dir(&builds)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(id) = name.to_str() else { continue };
            if id.starts_with('.') || !entry.file_type()?.is_dir() {
                continue;
            }
            // Older exports without a workbench record remain on disk.
            if !present(&entry.path().join("build.json"))? {
                continue;
            }
            match build_record(&lib, id) {
                Ok((record, _)) => history.items.push(record),
                Err(_) => history.unreadable += 1,
            }
        }
    }
    history.items.sort_by_key(|b| std::cmp::Reverse((b.created_at, b.id.clone())));
    lib.verify_opened()?;
    Ok(history)
}

// A file uses the ordinary SHA-256. For .app directories hash a stable,
// sorted list of relative names, file sizes, SHA-256 and execute bits.
#[derive(Debug, PartialEq)]
struct Fingerprint {
    sha256: String,
    bytes: u64,
    files: usize,
}
fn file_hash(path: &Path) -> Result<(u64, String)> {
    ensure!(path.symlink_metadata()?.is_file(), "Expected regular output file");
    let mut h = Sha256::new();
    let bytes = io::copy(&mut fs::File::open(path)?, &mut h)?;
    Ok((bytes, format!("{:x}", h.finalize())))
}
fn fingerprint(path: &Path) -> Result<Fingerprint> {
    if path.symlink_metadata()?.is_file() {
        let (bytes, sha256) = file_hash(path)?;
        return Ok(Fingerprint { bytes, sha256, files: 1 });
    }
    fn tree(path: &Path, base: &Path, fields: &mut BTreeMap<String, (u64, String, u32)>) -> Result<()> {
        ensure!(
            path.symlink_metadata()?.is_dir() && path.strip_prefix(base)?.components().count() < 48,
            "Invalid build directory"
        );
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let child = entry.path();
            if entry.file_type()?.is_dir() {
                tree(&child, base, fields)?;
            } else {
                let key = child.strip_prefix(base)?.to_str().context("Invalid output filename")?;
                #[cfg(not(windows))]
                ensure!(!key.contains('\\'), "Invalid output filename");
                let (bytes, hash) = file_hash(&child)?;
                #[cfg(unix)]
                let executable = {
                    use std::os::unix::fs::PermissionsExt;
                    child.symlink_metadata()?.permissions().mode() & 0o111
                };
                #[cfg(not(unix))]
                let executable = 0;
                ensure!(
                    fields.insert(key.replace('\\', "/"), (bytes, hash, executable)).is_none(),
                    "Duplicate output"
                );
            }
        }
        Ok(())
    }
    let mut items = BTreeMap::new();
    tree(path, path, &mut items)?;
    ensure!(!items.is_empty(), "Empty output");
    Ok(Fingerprint {
        bytes: items.values().map(|f| f.0).sum(),
        files: items.len(),
        sha256: digest(&serde_json::to_vec(&items)?),
    })
}

pub fn verify(lib: &Library, id: &str, expected: Option<&Build>) -> Result<PathBuf> {
    let lib = pin(lib, None)?;
    let (record, path) = build_record(&lib, id)?;
    ensure!(expected.is_none_or(|b| *b == record), changed());
    let meta = path.symlink_metadata().context(tr("找不到构建产物", "Build output missing"))?;
    ensure!(
        meta.is_dir() == (record.target == "macos" || record.target == "ios-sim"),
        "Invalid output type"
    );
    let current = fingerprint(&path)?;
    ensure!(
        current.bytes == record.bytes && current.files == record.files && current.sha256 == record.sha256,
        tr("构建产物已改变，请重新打包", "Build output changed. Rebuild the game.")
    );
    ensure!(build_record(&lib, id)?.0 == record && canonical(&path)? == path, changed());
    Ok(path)
}
fn valid_artifact(target: &str, path: &Path) -> bool {
    matches!(
        (target, path.extension().and_then(|e| e.to_str())),
        ("macos" | "ios-sim", Some("app"))
            | ("windows", Some("exe" | "zip"))
            | ("linux" | "web" | "wechat", Some("zip"))
            | ("ios", Some("ipa"))
            | ("android", Some("apk"))
    )
}

fn copy_output(src: &Path, dst: &Path, depth: u32) -> Result<()> {
    let meta = src.symlink_metadata()?;
    ensure!(depth <= 48 && (meta.is_file() || meta.is_dir()), "Invalid output entry");
    if meta.is_dir() {
        fs::create_dir(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_output(&entry.path(), &dst.join(entry.file_name()), depth + 1)?;
        }
    } else {
        let mut file = fs::File::create_new(dst)?;
        io::copy(&mut fs::File::open(src)?, &mut file)?;
        file.set_permissions(meta.permissions())?;
        file.sync_all()?;
    }
    Ok(())
}

pub(super) fn publish(
    lib: &Library,
    report: &Preflight,
    target: &Target,
    stage: &Path,
    info: &mut Value,
) -> Result<()> {
    let src = PathBuf::from(info["path"].as_str().context("Missing output path")?);
    let dir = src.parent().context("Invalid build location")?;
    ensure!(
        dir.parent() == Some(&stage.join("Builds"))
            && canonical(dir)? == dir
            && valid_artifact(target.target, &src),
        "Unexpected exporter output"
    );
    let artifact = src.file_name().and_then(|s| s.to_str()).context("Missing artifact name")?.to_owned();
    let stamp = library::stamp();
    let id = format!("{}-{stamp}", target.target);
    let builds = root(lib, true)?;
    let parent = directory_id(&builds)?;
    let dest = builds.join(&id);
    let buffer = stage::Folder::create(builds.join(format!(".publishing-{stamp}")))?;
    let mut artifact_hash = None;
    for key in ["path", "folder", "preview", "mapEditor"] {
        let Some(from) = info[key].as_str().map(PathBuf::from) else { continue };
        let name = from.file_name().and_then(|s| s.to_str()).context("Invalid output filename")?;
        leaf(name)?;
        ensure!(from.parent() == Some(dir), "Unexpected export location");
        let to = buffer.path.join(name);
        buffer.check()?;
        let expected = fingerprint(&from)?;
        copy_output(&from, &to, 0)?;
        ensure!(fingerprint(&to)? == expected, "Build output changed during copy");
        if key == "path" {
            artifact_hash = Some(expected);
        }
        info[key] = json!(dest.join(name));
    }
    let result = artifact_hash.context("Missing output hash")?;
    let record = Build {
        format: FORMAT_ID.into(),
        id: id.clone(),
        created_at: stamp.split('-').next().context("Stamp")?.parse::<u64>()? / 1000,
        project_id: report.project_id.clone(),
        version: report.version.clone(),
        engine_version: report.engine_version.into(),
        source_hash: report.source_hash.clone(),
        kind: report.kind.clone(),
        target: target.target.into(),
        artifact,
        bytes: result.bytes,
        sha256: result.sha256,
        files: result.files,
        settings: info.get("settings").cloned(),
        signing: info["signing"]
            .as_str()
            .unwrap_or(if target.target == "macos" { "ad-hoc" } else { "none" })
            .into(),
    };
    info["build"] = json!(record);
    let mut meta = fs::File::create_new(buffer.path.join("build.json"))?;
    meta.write_all(&serde_json::to_vec_pretty(info)?)?;
    meta.sync_all()?;
    drop(meta);
    // The visible directory is the commit point. Any earlier failure discards
    // only our own hidden folder and never replaces a previous good export.
    let _guard = lib.lock()?;
    ensure!(transfer::project_sources(lib, false)? == report.files, changed());
    lib.verify_opened()?;
    ensure!(root(lib, false)? == builds && directory_id(&builds)? == parent, changed());
    buffer.publish(&dest)
}
