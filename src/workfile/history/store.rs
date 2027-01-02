use super::*;
use std::io::Write;
const RECORD_LIMIT: u64 = 16 * 1024 * 1024;

pub(super) fn hash_id(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(super) fn directory(path: &Path, create: bool) -> Result<()> {
    if create && !present(path)? {
        fs::create_dir(path)?;
    }
    ensure!(path.symlink_metadata()?.is_dir(), "Invalid local directory {}", path.display());
    Ok(())
}
pub(crate) fn plain(path: &Path) -> Result<fs::File> {
    ensure!(path.symlink_metadata()?.is_file(), "Invalid source {}", path.display());
    let mut open = fs::OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = open.open(path)?;
    ensure!(file.metadata()?.is_file(), "Expected a regular file");
    Ok(file)
}
pub(super) fn limited(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    plain(path)?.take(max + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= max, "Oversized history data");
    Ok(data)
}
pub(super) fn hash(path: &Path) -> Result<String> {
    let mut sha = Sha256::new();
    io::copy(&mut plain(path)?, &mut sha)?;
    Ok(format!("{:x}", sha.finalize()))
}
pub(super) fn write_once(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_file_name(format!(".tmp-{}", library::stamp()));
    let mut output = fs::File::create_new(&temp)?;
    let result = (|| -> Result<()> {
        output.write_all(bytes)?;
        output.sync_all()?;
        drop(output);
        transfer::publish_new(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub(super) fn copy_checked(src: &Path, dest: &Path, expected: &str) -> Result<()> {
    let mut input = plain(src)?;
    let mut output = fs::File::create_new(dest)?;
    io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    drop(output);
    ensure!(hash(dest)? == expected, "Content changed or damaged: {}", src.display());
    Ok(())
}

// Even an internally consistent imported record cannot address a file that
// would not be included by the project's source scanner.
pub(super) fn relative(key: &str) -> Result<PathBuf> {
    let mut path = PathBuf::new();
    let mut parts = key.split('/').peekable();
    while let Some(part) = parts.next() {
        ensure!(
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with(['.', ' '])
                && !part.chars().any(char::is_control)
                && !part.contains(['\\', ':']),
            "Unsafe history path"
        );
        #[cfg(windows)]
        {
            let stem = part.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
            ensure!(
                !matches!(stem.as_str(), "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$")
                    && !(stem.len() == 4
                        && (stem.starts_with("COM") || stem.starts_with("LPT"))
                        && stem.as_bytes()[3].is_ascii_digit()),
                "Reserved Windows name"
            );
        }
        path.push(part);
        if path.parent() == Some(Path::new("scripts")) && part.eq_ignore_ascii_case("main.js") {
            ensure!(part == "main.js", "Use canonical script entry {SCRIPT}");
        }
        ensure!(
            path.components().count() <= 33 && transfer::selected(&path, parts.peek().is_some()),
            "Invalid history source {key}"
        );
    }
    Ok(path)
}

impl Record {
    fn info(&self, id: String) -> Result<Snapshot> {
        let time = self.stamp.split('-').next().context("Missing timestamp")?.parse::<u64>()?;
        Ok(Snapshot {
            id,
            created_at: time / 1000,
            cause: self.cause.clone(),
            note: self.note.clone(),
            file_count: self.files.len(),
        })
    }
    pub(super) fn validate(&self, project: &str) -> Result<()> {
        ensure!(
            self.schema == FORMAT_VERSION && self.project_id == project && identifier(&self.stamp),
            "Snapshot belongs to another project or version"
        );
        ensure!(
            self.note.chars().count() <= 80 && !self.note.chars().any(char::is_control),
            tr("快照名称最多 80 个字符", "Use up to 80 characters for the snapshot name")
        );
        ensure!(self.files.contains_key(FILE), "Snapshot has no project metadata");
        for (key, hash) in &self.files {
            relative(key)?;
            ensure!(hash_id(hash), "Invalid history object");
        }
        Ok(())
    }
}
impl History {
    pub(super) fn excerpt(&self, change: &Change, budget: &mut u64) -> Result<Option<Excerpt>> {
        if !matches!(
            change.path.rsplit('.').next(),
            Some("js" | "mjs" | "ts" | "json" | "md" | "txt" | "css" | "html")
        ) {
            return Ok(None);
        }
        let mut read = |path: &Path, id: &str| -> Result<Option<String>> {
            let size = path.symlink_metadata()?.len();
            if size > 512 * 1024 || size > *budget {
                return Ok(None);
            }
            *budget -= size;
            let data = limited(path, size)?;
            ensure!(digest(&data) == id, "Content changed or damaged: {}", change.path);
            Ok(String::from_utf8(data).ok())
        };
        let current = match &change.before {
            None => Some(String::new()),
            Some(id) => read(&self.source(&change.path, false)?, id)?,
        };
        let target = match &change.after {
            None => Some(String::new()),
            Some(id) => read(&self.object(id)?, id)?,
        };
        let (Some(a), Some(b)) = (current, target) else { return Ok(None) };
        let offset =
            a.chars().zip(b.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum::<usize>();
        let prefix = &a[..offset];
        let context = prefix.rsplit('\n').next().unwrap_or("");
        let skip = context.chars().count().saturating_sub(8);
        let extract = |text: &str| {
            let line = &text[offset - context.len()..];
            let value = line
                .chars()
                .take_while(|c| *c != '\n')
                .skip(skip)
                .filter(|c| !c.is_control())
                .take(130)
                .collect::<String>();
            if skip > 0 { format!("…{value}") } else { value }
        };
        Ok(Some(Excerpt {
            line: prefix.bytes().filter(|v| *v == b'\n').count() + 1,
            current: extract(&a),
            target: extract(&b),
        }))
    }
    pub(super) fn source(&self, key: &str, create: bool) -> Result<PathBuf> {
        let relative = relative(key)?;
        let mut parent = self.lib.0.clone();
        if let Some(rel) = relative.parent() {
            for (depth, part) in rel.iter().enumerate() {
                parent.push(part);
                if create || present(&parent)? {
                    directory(&parent, create)?;
                    // The scanner normalizes the reserved top-level folders.
                    // Nested folders keep their on-disk names. An alias would
                    // be invisible under the requested key during rollback.
                    if depth > 0 {
                        let mut exact = false;
                        for entry in fs::read_dir(parent.parent().context("Missing parent")?)? {
                            if entry?.file_name() == part {
                                exact = true;
                                break;
                            }
                        }
                        ensure!(
                            exact,
                            tr_format!(
                                "文件夹名称拼写冲突，请先核对大小写后重试 · {key}",
                                "Check the folder name and capitalization before retrying · {key}"
                            )
                        );
                    }
                }
            }
        }
        Ok(self.lib.0.join(relative))
    }
    pub(super) fn object(&self, id: &str) -> Result<PathBuf> {
        ensure!(hash_id(id), "Invalid object ID");
        let dir = self.base.join("objects");
        directory(&dir, false)?;
        Ok(dir.join(id))
    }
    pub(super) fn record(&self, id: &str) -> Result<Record> {
        self.load_record(id, false)
    }
    pub(super) fn load_record(&self, id: &str, proposal: bool) -> Result<Record> {
        ensure!(hash_id(id), "Invalid snapshot ID");
        let dir = self.base.join(if proposal { "targets" } else { "snapshots" });
        directory(&dir, false)?;
        let bytes = limited(&dir.join(format!("{id}.json")), RECORD_LIMIT)?;
        ensure!(digest(&bytes) == id, "Snapshot data changed");
        let record: Record = serde_json::from_slice(&bytes)?;
        record.validate(&self.project)?;
        Ok(record)
    }
    pub(super) fn list(&self) -> Result<Timeline> {
        let mut out = Timeline::default();
        let dir = self.base.join("snapshots");
        if !present(&dir)? {
            return Ok(out);
        }
        directory(&dir, false)?;
        let mut sorted = Vec::new();
        for file in fs::read_dir(dir)? {
            let file = file?;
            let name = file.file_name();
            let Some(id) = name.to_str().and_then(|s| s.strip_suffix(".json")) else { continue };
            match self.record(id).and_then(|record| Ok((record.stamp.clone(), record.info(id.into())?))) {
                Ok(item) => sorted.push(item),
                Err(_) => out.unreadable += 1,
            }
        }
        sorted.sort_by(|a, b| b.0.cmp(&a.0));
        out.snapshots = sorted.into_iter().map(|item| item.1).collect();
        Ok(out)
    }
    pub(super) fn prepare(&self) -> Result<()> {
        self.lib.verify_opened()?;
        for dir in [
            self.lib.0.join(".forge"),
            self.base.clone(),
            self.base.join("objects"),
            self.base.join("snapshots"),
        ] {
            directory(&dir, true)?;
        }
        Ok(())
    }
    pub(super) fn save(&self, files: Files, cause: Cause, note: &str) -> Result<Snapshot> {
        let record = Record {
            schema: FORMAT_VERSION,
            project_id: self.project.clone(),
            stamp: library::stamp(),
            cause,
            note: note.into(),
            files,
        };
        record.validate(&self.project)?;
        let data = serde_json::to_vec(&record)?;
        ensure!(data.len() as u64 <= RECORD_LIMIT, "Too many files for a snapshot");
        self.prepare()?;
        let mut verified = HashSet::new();
        for (path, id) in &record.files {
            if !verified.insert(id) {
                continue;
            }
            let object = self.object(id)?;
            if present(&object)? {
                ensure!(hash(&object)? == *id, "Damaged history object {id}");
                continue;
            }
            let src = self.source(path, false)?;
            let temp = object.with_file_name(format!(".tmp-{}", library::stamp()));
            let result = copy_checked(&src, &temp, id).and_then(|_| transfer::publish_new(&temp, &object));
            if result.is_err() {
                let _ = fs::remove_file(&temp);
            }
            result?;
        }
        ensure!(
            self.current()? == record.files,
            tr("保存期间文件已变化，请重试", "Project changed during snapshot. Try again.")
        );
        self.lib.verify_opened()?;
        let id = digest(&data);
        let dir = self.base.join("snapshots");
        directory(&dir, false)?;
        write_once(&dir.join(format!("{id}.json")), &data)?;
        record.info(id)
    }
}
