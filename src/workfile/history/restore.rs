//! Prepare all new bytes before parking any originals. A durable marker and
//! two immutable manifests describe the operation. Moves never replace an
//! unexpected destination, even if an external tool edits without our lock.
use super::*;
use store::{copy_checked, directory, hash, hash_id, limited, write_once};

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Journal {
    project_id: String,
    directory: String,
    before: String,
    after: String,
    stage_directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proposal: Option<String>,
}
impl Journal {
    fn read(base: &Path) -> Result<Self> {
        let journal: Self = serde_json::from_slice(&limited(&base.join(PENDING), 4096)?)?;
        ensure!(
            hash_id(&journal.before)
                && hash_id(&journal.after)
                && identifier(&journal.project_id)
                && journal.proposal.as_deref().is_none_or(hash_id),
            "Invalid recovery record"
        );
        Ok(journal)
    }
}

struct Transaction<'a> {
    history: &'a History,
    stage: PathBuf,
    journal: Journal,
    edits: Vec<Change>,
}

impl History {
    fn check_meta(&self, record: &Record) -> Result<()> {
        let id = record.files.get(FILE).context("Missing project metadata")?;
        let bytes = limited(&self.object(id)?, 65536)?;
        ensure!(digest(&bytes) == *id, "Damaged project metadata");
        let meta: Manifest = serde_json::from_slice(&bytes)?;
        meta.validate()?;
        ensure!(meta.project_id == self.project, "Cannot change project identity");
        Ok(())
    }
    pub(super) fn apply(
        &self,
        files: Files,
        id: &str,
        target: &Record,
        proposal: Option<&str>,
    ) -> Result<Restored> {
        let edits = ordered(&files, &target.files);
        let mut report = Restored { snapshot: id.into(), safety_snapshot: None, changed: edits.len() };
        if edits.is_empty() {
            return Ok(report);
        }
        // Unchanged metadata may only enter the object store when the
        // first safety snapshot is saved. Verify changes before saving.
        if files.get(FILE) != target.files.get(FILE) {
            self.check_meta(target)?;
        }
        let cause = if proposal.is_some() { Cause::BeforeProposal } else { Cause::BeforeRestore };
        let safety = self.save(files, cause, "")?;
        let before = self.record(&safety.id)?;
        self.check_meta(&before)?;
        let tx = Transaction::prepare(self, edits, &safety.id, id, &before, proposal)?;
        let result = tx.install().and_then(|_| {
            ensure!(self.current()? == target.files, "Project changed during restore");
            // Validate the installed entry without invoking any project code.
            // A damaged imported snapshot must not leave the editor unable to open.
            design::Design::load(&self.lib)?.active.context("Missing restored project metadata")?;
            tx.check_originals()?;
            tx.finish(true)
        });
        if let Err(error) = result {
            if let Err(other) = tx.rollback() {
                bail!(
                    "{error:#}. {} {other:#}",
                    tr("回退未完成，已保留原文件。", "Rollback incomplete. Original files retained.")
                );
            }
            return Err(error.context(tr("已回退未完成的恢复", "Rolled back interrupted restore")));
        }
        report.safety_snapshot = Some(safety.id);
        Ok(report)
    }
}
fn ordered(from: &Files, to: &Files) -> Vec<Change> {
    let mut edits = changes(from, to);
    // A missing or unparsable entry can be repaired without losing access
    // to the project identity. The manifest itself is installed last.
    // Remove first so an extension or filename that only changes case is
    // also restorable on a case-insensitive volume. Rollback runs in reverse.
    edits.sort_by_key(|edit| (edit.path == FILE, edit.after.is_some(), edit.before.is_none()));
    edits
}

impl<'a> Transaction<'a> {
    fn prepare(
        history: &'a History,
        edits: Vec<Change>,
        before: &str,
        after: &str,
        current: &Record,
        proposal: Option<&str>,
    ) -> Result<Self> {
        let retained = history.base.join("retained");
        directory(&retained, true)?;
        let stage = retained.join(before);
        fs::create_dir(&stage)?;
        let journal = Journal {
            directory: history.directory.clone(),
            project_id: history.project.clone(),
            before: before.into(),
            after: after.into(),
            stage_directory: directory_id(&stage)?,
            proposal: proposal.map(str::to_owned),
        };
        let tx = Self { history, stage, journal, edits };
        let prepared = (|| -> Result<()> {
            let removed = tx
                .edits
                .iter()
                .filter(|e| e.after.is_none())
                .map(|e| e.path.to_lowercase())
                .collect::<HashSet<_>>();
            let mut names = BTreeMap::new();
            for (i, edit) in tx.edits.iter().enumerate() {
                let source = history.source(&edit.path, false)?;
                if edit.before.is_none() {
                    ensure!(
                        !present(&source)? || removed.contains(&edit.path.to_lowercase()),
                        "Occupied path {}",
                        edit.path
                    );
                } else {
                    names.insert(format!("old-{i}"), &edit.path);
                }
                if let Some(hash) = &edit.after {
                    names.insert(format!("new-{i}"), &edit.path);
                    copy_checked(&history.object(hash)?, &tx.next(i), hash)?;
                }
            }
            write_once(&tx.stage.join("files.json"), &serde_json::to_vec_pretty(&names)?)?;
            ensure!(history.current()? == current.files, "Files changed during preparation");
            history.lib.verify_opened()?;
            tx.check_stage()?;
            write_once(&history.base.join(PENDING), &serde_json::to_vec(&tx.journal)?)
        })();
        if let Err(e) = prepared {
            if tx.check_stage().is_ok() {
                let _ = fs::remove_dir_all(&tx.stage);
            }
            return Err(e);
        }
        Ok(tx)
    }
    fn next(&self, i: usize) -> PathBuf {
        self.stage.join(format!("new-{i}"))
    }
    fn old(&self, i: usize) -> PathBuf {
        self.stage.join(format!("old-{i}"))
    }
    fn check_stage(&self) -> Result<()> {
        self.history.anchor()?;
        directory(&self.history.base.join("retained"), false)?;
        ensure!(directory_id(&self.stage)? == self.journal.stage_directory, "Recovery directory changed");
        Ok(())
    }
    fn check_originals(&self) -> Result<()> {
        self.guard()?;
        for (i, edit) in self.edits.iter().enumerate() {
            if let Some(expected) = &edit.before {
                ensure!(
                    hash(&self.old(i))? == *expected,
                    tr_format!(
                        "原文件 {} 又被修改，已保留在历史原件中",
                        "Late edit to {}. See retained originals.",
                        edit.path
                    )
                );
            }
        }
        Ok(())
    }
    fn guard(&self) -> Result<()> {
        self.check_stage()?;
        ensure!(Journal::read(&self.history.base)? == self.journal, "Recovery record changed");
        Ok(())
    }
    fn install(&self) -> Result<()> {
        for (i, edit) in self.edits.iter().enumerate() {
            self.install_one(i, edit)?;
        }
        Ok(())
    }
    fn install_one(&self, i: usize, edit: &Change) -> Result<()> {
        self.guard()?;
        ensure!(
            manifest(&self.history.lib)?.is_some_and(|m| m.project_id == self.history.project),
            "Project identity changed"
        );
        let dest = self.history.source(&edit.path, true)?;
        if let Some(before) = &edit.before {
            let old = self.old(i);
            ensure!(hash(&dest)? == *before, "Source changed: {}", edit.path);
            transfer::publish_new(&dest, &old)?;
            if hash(&old).as_ref().ok() != Some(before) {
                transfer::publish_new(&old, &dest)?;
                bail!("Source changed: {}", edit.path);
            }
        }
        if let Some(after) = &edit.after {
            let staged = self.next(i);
            ensure!(hash(&staged)? == *after, "Staged data changed: {}", edit.path);
            self.guard()?;
            transfer::publish_new(&staged, &self.history.source(&edit.path, false)?)?;
        }
        Ok(())
    }
    fn rollback(&self) -> Result<()> {
        self.guard()?;
        let live = self.history.current()?;
        for (i, edit) in self.edits.iter().enumerate().rev() {
            self.guard()?;
            if present(&self.history.lib.0.join(FILE))? {
                ensure!(
                    manifest(&self.history.lib)?.is_some_and(|m| m.project_id == self.history.project),
                    "Project identity changed"
                );
            }
            // Exact spelling matters when an old and new name resolve to the
            // same inode. The reverse order removes an installed alias first.
            let actual = live.get(&edit.path);
            if actual == edit.before.as_ref() {
                continue;
            }
            let dest = self.history.source(&edit.path, false)?;
            let next = self.next(i);
            if let Some(current) = actual {
                ensure!(
                    edit.after.as_ref() == Some(current) && !present(&next)? && hash(&dest)? == *current,
                    "External edit at {}. Keep a copy and move the conflicting file before retrying recovery.",
                    edit.path
                );
                transfer::publish_new(&dest, &next)?;
                if hash(&next).as_ref().ok() != Some(current) {
                    transfer::publish_new(&next, &dest)?;
                    bail!("Concurrent edit: {}", edit.path);
                }
            }
            if let Some(expected) = &edit.before {
                self.guard()?;
                let dest = self.history.source(&edit.path, true)?;
                let parked = self.old(i);
                if present(&parked)? && hash(&parked)? == *expected {
                    transfer::publish_new(&parked, &dest)?;
                } else {
                    // A missing or subsequently edited parked inode is not
                    // proof that this path was untouched. Use verified bytes.
                    let temp = self.stage.join(format!("retry-{}", library::stamp()));
                    copy_checked(&self.history.object(expected)?, &temp, expected)?;
                    self.guard()?;
                    transfer::publish_new(&temp, &dest)?;
                }
            }
        }
        let restored = self.history.current()?;
        for edit in &self.edits {
            ensure!(restored.get(&edit.path) == edit.before.as_ref(), "Recovery incomplete: {}", edit.path);
        }
        self.finish(false)
    }
    fn finish(&self, commit: bool) -> Result<()> {
        self.guard()?;
        ensure!(
            manifest(&self.history.lib)?.is_some_and(|meta| meta.project_id == self.history.project),
            "Project identity changed"
        );
        let marker = self.history.base.join(PENDING);
        if commit && let Some(id) = self.journal.proposal.as_deref() {
            // Committing the edits and marking the proposal as consumed share
            // one atomic move. Until then recovery rolls back and keeps it open.
            transfer::publish_new(&marker, &self.history.decision(id, true)?)?;
        } else {
            fs::remove_file(marker)?;
        }
        // Another process can keep writing an open handle after the final
        // hash check, even after this call returns. Keep the detached inodes
        // and their path map separate from immutable history objects.
        Ok(())
    }
}

#[derive(Clone)]
pub struct Recovery {
    pub path: PathBuf,
    journal: Journal,
}
impl Recovery {
    pub fn id(&self) -> &str {
        &self.journal.project_id
    }
    pub fn directory(&self) -> &str {
        &self.journal.directory
    }
    pub fn load(lib: &Library) -> Result<Option<Self>> {
        check_directories(lib)?;
        let base = history_dir(lib);
        if !present(&base)? {
            return Ok(None);
        }
        directory(&base, false)?;
        if !present(&base.join(PENDING))? {
            return Ok(None);
        }
        let journal = Journal::read(&base)?;
        ensure!(
            directory_id(&lib.0)? == journal.directory && canonical(&lib.0)? == lib.0,
            "Project changed. Open the original folder."
        );
        Ok(Some(Self { path: lib.0.clone(), journal }))
    }
    pub fn rollback(&self) -> Result<Value> {
        recover(&Library::at(self.path.clone()), &self.journal)
    }
}
fn recover(lib: &Library, confirmed: &Journal) -> Result<Value> {
    ensure!(canonical(&lib.0)? == lib.0, "Project moved");
    check_directories(lib)?;
    let base = history_dir(lib);
    directory(&base, false)?;
    let journal = Journal::read(&base)?;
    ensure!(&journal == confirmed, "Pending operation changed");
    ensure!(directory_id(&lib.0)? == journal.directory, "Project changed");
    let lock = lib.lock_file()?;
    lock.try_lock().context("Project busy")?;
    let history = History {
        lib: lib.clone(),
        project: journal.project_id.clone(),
        directory: journal.directory.clone(),
        base,
    };
    history.anchor()?;
    let before = history.record(&journal.before)?;
    let after = history.load_record(&journal.after, journal.proposal.is_some())?;
    history.check_meta(&before)?;
    history.check_meta(&after)?;
    let edits = ordered(&before.files, &after.files);
    let stage = history.base.join("retained").join(&journal.before);
    let tx = Transaction { history: &history, stage, journal, edits };
    tx.guard()?;
    if present(&lib.0.join(FILE))? {
        ensure!(manifest(lib)?.is_some_and(|m| m.project_id == history.project), "Project changed");
    } else {
        // The process may have stopped between the two exclusive moves.
        // The saved manifest and directory were verified above.
        ensure!(tx.edits.iter().any(|e| e.path == FILE), "Missing project metadata");
    }
    tx.rollback()?;
    Ok(json!({"recovered":true,"safetySnapshot":tx.journal.before}))
}

#[cfg(test)]
pub(super) fn interrupt_proposal(history: &History, id: &str, key: &str) -> Result<()> {
    let _lock = history.lib.lock()?;
    let current = history.current()?;
    let saved = history.save(current.clone(), Cause::BeforeProposal, "")?;
    let before = history.record(&saved.id)?;
    let after = history.load_record(key, true)?;
    let tx =
        Transaction::prepare(history, ordered(&current, &after.files), &saved.id, key, &before, Some(id))?;
    tx.install()
}
#[cfg(test)]
pub(crate) fn interrupt_restore(lib: &Library, id: &str) -> Result<()> {
    let history = History::open(lib)?;
    let lock = history.lib.lock()?;
    let current = history.current()?;
    let saved = history.save(current.clone(), Cause::BeforeRestore, "")?;
    let before = history.record(&saved.id)?;
    let tx = Transaction::prepare(
        &history,
        ordered(&current, &history.record(id)?.files),
        &saved.id,
        id,
        &before,
        None,
    )?;
    tx.install()?;
    drop(lock);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::workfile::history::tests::project;
    fn recover(lib: &Library) -> Result<Value> {
        Recovery::load(lib)?.context("No pending restore")?.rollback()
    }

    // Simulate a process going away at each possible file boundary, including
    // the gap after nova.json was parked and before it was replaced.
    #[test]
    fn every_interrupted_step_rolls_back_to_the_original_bytes() -> Result<()> {
        for boundary in 0..=8 {
            let (_tmp, lib) = project()?;
            let store = History::open(&lib)?;
            let first = snapshot(&lib, "first")?;
            fs::write(lib.0.join(SCRIPT), b"later")?;
            fs::remove_file(lib.0.join("web/demo.js"))?;
            fs::write(lib.0.join("src.png"), b"later")?;
            manage::rename(&lib, "After", None, None)?;
            let current = store.current()?;
            let saved = store.save(current.clone(), Cause::BeforeRestore, "")?;
            let before = store.record(&saved.id)?;
            let edits = ordered(&current, &store.record(&first.id)?.files);
            assert_eq!(edits.len(), 4);
            let tx = Transaction::prepare(&store, edits, &saved.id, &first.id, &before, None)?;
            assert!(check_root(&lib).is_err());
            assert!(snapshot(&lib, "incomplete").is_err());
            for (i, edit) in tx.edits.iter().enumerate() {
                if boundary == 2 * i {
                    break;
                }
                if boundary == 2 * i + 1 {
                    if edit.before.is_some() {
                        transfer::publish_new(&store.source(&edit.path, false)?, &tx.old(i))?;
                    }
                    break;
                }
                tx.install_one(i, edit)?;
            }
            drop(tx);
            assert!(recover(&lib)?["recovered"] == true);
            check_root(&lib)?;
            assert_eq!(current, store.current()?);
            assert!(!store.base.join(PENDING).exists());
        }
        Ok(())
    }
    #[test]
    fn external_edits_are_not_overwritten_during_recovery() -> Result<()> {
        let (tmp, lib) = project()?;
        let store = History::open(&lib)?;
        let first = snapshot(&lib, "first")?;
        let script = lib.0.join(SCRIPT);
        fs::write(&script, b"later")?;
        let current = store.current()?;
        let saved = store.save(current.clone(), Cause::BeforeRestore, "")?;
        let before = store.record(&saved.id)?;
        let tx = Transaction::prepare(
            &store,
            ordered(&current, &store.record(&first.id)?.files),
            &saved.id,
            &first.id,
            &before,
            None,
        )?;
        tx.install()?;
        fs::write(&script, b"edited externally")?;
        assert!(recover(&lib).is_err());
        assert_eq!(fs::read(&script)?, b"edited externally");
        assert_eq!(fs::read(tx.old(0))?, b"later");
        fs::rename(&script, tmp.0.join("retained"))?;
        recover(&lib)?;
        assert_eq!(fs::read(&script)?, b"later");
        Ok(())
    }
}
