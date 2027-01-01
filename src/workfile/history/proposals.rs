//! Proposals are local inputs. Neither a filename nor a patch from a model
//! grants permission to write a project file. Rebuild each candidate from
//! the currently opened project and require the same review at acceptance.
use super::*;
use store::{directory, hash_id, limited, write_once};
mod balance;
pub use balance::generate;
mod candidate;
#[cfg(test)]
mod tests;

type Output = BTreeMap<String, Vec<u8>>;
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Battle,
    Draft,
    Balance,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Payload {
    Battle { before: Option<Box<battle::Rules>>, rules: Box<battle::Rules> },
    Draft,
    Balance { edits: Vec<balance::Edit> },
}
impl Payload {
    fn kind(&self) -> Kind {
        match self {
            Self::Battle { .. } => Kind::Battle,
            Self::Draft => Kind::Draft,
            Self::Balance { .. } => Kind::Balance,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Proposal {
    project_id: String,
    brief_hash: String,
    // Early 0.5 battle proposals carried a full "before" instead.
    #[serde(default)]
    basis: Option<String>,
    #[serde(default)]
    stamp: String,
    #[serde(default)]
    label: String,
    #[serde(flatten)]
    payload: Payload,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub created_at: u64,
}
#[derive(Serialize, Default)]
pub struct Queue {
    pub items: Vec<Item>,
    pub unreadable: usize,
}
#[derive(Debug, Serialize)]
pub struct Field {
    pub file: String,
    pub pointer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub expected_revision: String,
    pub files: Vec<Change>,
    pub fields: Vec<Field>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub id: String,
    pub safety_snapshot: String,
    pub changed: usize,
}

fn stale() -> &'static str {
    tr("提案依据已改变，请重新生成或拒绝此提案", "Source changed. Regenerate or reject this proposal.")
}
fn title(label: &str) -> Result<()> {
    ensure!(
        crate::play::valid(label, 80),
        tr("请填写 1 至 80 字的提案名", "Use 1–80 characters for the name")
    );
    Ok(())
}
fn basis(files: &Files, payload: &Payload) -> Result<String> {
    let mut selected = BTreeMap::new();
    for (path, hash) in files {
        if matches!(path.as_str(), FILE | ENTRY | SCRIPT | battle::DRAFT | battle::LIVE | "web.json")
            || matches!(payload, Payload::Draft) && path == "plan.json"
            || matches!(payload, Payload::Balance { .. }) && path.starts_with("content/")
        {
            selected.insert(path, hash);
        }
    }
    Ok(digest(&serde_json::to_vec(&selected)?))
}

impl History {
    fn inbox(&self, create: bool) -> Result<PathBuf> {
        self.lib.verify_opened()?;
        let dir = self.lib.0.join(".forge/proposals");
        if create || present(&dir)? {
            directory(&self.lib.0.join(".forge"), create)?;
            directory(&dir, create)?;
        }
        Ok(dir)
    }
    pub(super) fn decision(&self, id: &str, create: bool) -> Result<PathBuf> {
        self.anchor()?;
        ensure!(hash_id(id), "Invalid proposal id");
        let dir = self.base.join("decisions");
        if create || present(&dir)? {
            directory(&self.base, create)?;
            directory(&dir, create)?;
        }
        Ok(dir.join(format!("{id}.json")))
    }
    fn pending(&self, id: &str) -> Result<()> {
        ensure!(
            !present(&self.decision(id, false)?)?,
            tr("提案已处理，请刷新列表", "Already decided. Refresh the list.")
        );
        Ok(())
    }
    fn read_proposal(&self, path: &Path) -> Result<(Item, Proposal)> {
        let bytes = limited(path, MAX_BYTES)?;
        let id = digest(&bytes);
        let data: Proposal = serde_json::from_slice(&bytes)?;
        let stem = path.file_stem().and_then(|v| v.to_str()).context("Proposal filename")?;
        ensure!(data.project_id == self.project && hash_id(&data.brief_hash), "Foreign proposal");
        let (stamp, label) = if let Some(raw) = stem.strip_suffix("-battle") {
            ensure!(
                data.basis.is_none() && matches!(&data.payload, Payload::Battle { before: Some(_), .. }),
                "Invalid legacy proposal"
            );
            (raw, tr("战斗规则", "Battle rules").to_owned())
        } else {
            ensure!(id == stem && data.basis.as_deref().is_some_and(hash_id), "Proposal data changed");
            title(&data.label)?;
            (data.stamp.as_str(), data.label.clone())
        };
        ensure!(identifier(stamp), "Invalid proposal timestamp");
        let created_at = stamp.split('-').next().context("Missing timestamp")?.parse::<u64>()? / 1000;
        Ok((Item { id, created_at, label, kind: data.payload.kind() }, data))
    }
    fn lookup(&self, id: &str) -> Result<Proposal> {
        self.pending(id)?;
        let folder = self.inbox(false)?;
        // Only use a digest as a filename. Older proposal names come from
        // directory enumeration, never from a user-supplied path.
        let exact = folder.join(format!("{id}.json"));
        if present(&exact)? {
            return Ok(self.read_proposal(&exact)?.1);
        }
        for path in fs::read_dir(folder)? {
            let path = path?.path();
            if path.file_name().and_then(|s| s.to_str()).is_some_and(|s| s.ends_with("-battle.json"))
                && let Ok((item, data)) = self.read_proposal(&path)
                && item.id == id
            {
                return Ok(data);
            }
        }
        bail!(tr("找不到提案，请刷新", "Proposal not found. Refresh the list."))
    }
    // The caller holds the pinned project lock, including dispatch jobs.
    fn submit(&self, label: &str, payload: Payload, files: Files) -> Result<Item> {
        title(label)?;
        let data = Proposal {
            project_id: self.project.clone(),
            brief_hash: brief_hash(&self.lib)?,
            basis: Some(basis(&files, &payload)?),
            stamp: library::stamp(),
            label: label.into(),
            payload,
        };
        if let Payload::Balance { edits } = &data.payload {
            balance::build(self, &files, edits)?;
        }
        let bytes = serde_json::to_vec_pretty(&data)?;
        ensure!(bytes.len() as u64 <= MAX_BYTES, "Proposal too large");
        let id = digest(&bytes);
        let path = self.inbox(true)?.join(format!("{id}.json"));
        ensure!(self.current()? == files && brief_hash(&self.lib)? == data.brief_hash, stale());
        self.lib.verify_opened()?;
        write_once(&path, &bytes)?;
        Ok(self.read_proposal(&path)?.0)
    }
}
pub(crate) fn save_battle(lib: &Library, before: &battle::Rules, rules: &battle::Rules) -> Result<PathBuf> {
    let h = History::open(lib)?;
    let files = h.current()?;
    let baseline = crate::project::authored(&h.lib)?;
    ensure!(baseline.clone().unwrap_or_default() == *before, stale());
    let item = h.submit(
        &rules.title,
        Payload::Battle { before: baseline.map(Box::new), rules: Box::new(rules.clone()) },
        files,
    )?;
    Ok(h.inbox(false)?.join(format!("{}.json", item.id)))
}
pub fn propose_draft(lib: &Library, expected: Option<&Plan>) -> Result<Item> {
    let h = History::open(lib)?;
    let _lock = h.lib.lock()?;
    let files = h.current()?;
    let draft = design::read_plan(&h.lib, &design::brief(&h.lib)?)
        .context(tr("请先生成可玩的策划草稿", "Generate a playable draft first"))?;
    ensure!(expected.is_none_or(|p| p == &draft), stale());
    ensure!(draft.game.is_some(), tr("草稿还没有玩法", "The draft has no gameplay yet"));
    let label = draft.title.trim().chars().take(80).collect::<String>();
    h.submit(&label, Payload::Draft, files)
}
pub fn propose_balance(lib: &Library, label: &str, edits: &Value) -> Result<Item> {
    let h = History::open(lib)?;
    let _lock = h.lib.lock()?;
    balance::check_game(&h.lib)?;
    h.submit(label.trim(), Payload::Balance { edits: serde_json::from_value(edits.clone())? }, h.current()?)
}
pub fn list(lib: &Library) -> Result<Queue> {
    let h = History::open(lib)?;
    let mut queue = Queue::default();
    let folder = h.inbox(false)?;
    if present(&folder)? {
        for file in fs::read_dir(folder)? {
            let path = file?.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            match h.read_proposal(&path) {
                Ok((item, _)) => {
                    if !present(&h.decision(&item.id, false)?)? {
                        queue.items.push(item);
                    }
                }
                Err(_) => queue.unreadable += 1,
            }
        }
    }
    queue.items.sort_by_key(|a| (std::cmp::Reverse(a.created_at), a.id.clone()));
    h.lib.verify_opened()?;
    Ok(queue)
}
pub fn reject(lib: &Library, id: &str) -> Result<()> {
    let h = History::open(lib)?;
    let _lock = h.lib.lock()?;
    h.lookup(id)?;
    let record = json!({"projectId":h.project,"rejected":id,"stamp":library::stamp()});
    h.lib.verify_opened()?;
    write_once(&h.decision(id, true)?, &serde_json::to_vec(&record)?)
}

impl History {
    fn evaluate(&self, id: &str) -> Result<(Review, Files, candidate::Candidate)> {
        let data = self.lookup(id)?;
        let files = self.current()?;
        ensure!(brief_hash(&self.lib)? == data.brief_hash, stale());
        if let Some(fingerprint) = &data.basis {
            ensure!(basis(&files, &data.payload)? == *fingerprint, stale());
        }
        let candidate = candidate::build(self, &files, data.payload)?;
        let mut fields = Vec::new();
        let mut next = files.clone();
        for (key, bytes) in &candidate.output {
            let version = digest(bytes);
            if files.get(key) == Some(&version) {
                continue;
            }
            let original = self.source(key, false)?;
            let previous = if let Some(expected) = files.get(key) {
                let saved = limited(&original, 2 * 1024 * 1024)?;
                ensure!(digest(&saved) == *expected, stale());
                Some(saved)
            } else {
                ensure!(!present(&original)?, stale());
                None
            };
            candidate::describe(key, previous.as_deref(), bytes, &mut fields)?;
            next.insert(key.to_string(), version);
        }
        let changes = changes(&files, &next);
        ensure!(!changes.is_empty(), tr("内容已经相同，无需应用", "No changes to apply"));
        ensure!(self.current()? == files && brief_hash(&self.lib)? == data.brief_hash, stale());
        self.lib.verify_opened()?;
        let version = digest(&serde_json::to_vec(&(id, self.revision(&files)?, &changes))?);
        let review = Review { id: id.to_string(), expected_revision: version, files: changes, fields };
        Ok((review, files, candidate))
    }
    // Targets are private recovery data. A rejected, untested or interrupted
    // proposal can never be picked from the regular snapshot list.
    fn stage_proposal(&self, mut files: Files, output: Output) -> Result<(String, Record)> {
        self.prepare()?;
        for (key, bytes) in output {
            let id = digest(&bytes);
            let path = self.object(&id)?;
            if present(&path)? {
                ensure!(store::hash(&path)? == id, "Damaged history object {id}");
            } else {
                write_once(&path, &bytes)?;
            }
            files.insert(key, id);
        }
        let image = Record {
            schema: FORMAT_VERSION,
            project_id: self.project.clone(),
            stamp: library::stamp(),
            cause: Cause::BeforeProposal,
            note: String::new(),
            files,
        };
        image.validate(&self.project)?;
        let bytes = serde_json::to_vec(&image)?;
        let id = digest(&bytes);
        let folder = self.base.join("targets");
        directory(&folder, true)?;
        write_once(&folder.join(format!("{id}.json")), &bytes)?;
        Ok((id.clone(), self.load_record(&id, true)?))
    }
}
pub fn review(lib: &Library, id: &str) -> Result<Review> {
    let h = History::open(lib)?;
    Ok(h.evaluate(id)?.0)
}
pub fn accept(lib: &Library, id: &str, expected: &str) -> Result<Applied> {
    let h = History::open(lib)?;
    let _lock = h.lib.lock()?;
    let (review, files, candidate) = h.evaluate(id)?;
    ensure!(
        review.expected_revision == expected,
        tr("工程已变化，请重新比较", "Project changed. Compare again.")
    );
    // Only explicit acceptance may probe draft code. Never run code while
    // listing, reading, rejecting, or recovering a proposal.
    if let Some((program, dimension)) = candidate.script {
        program.probe()?;
        ensure!(program.dimension()? == dimension, "Script dimension mismatch");
    }
    let (key, target) = h.stage_proposal(files.clone(), candidate.output)?;
    h.pending(id)?;
    let result = h.apply(files, &key, &target, Some(id))?;
    Ok(Applied {
        id: id.into(),
        safety_snapshot: result.safety_snapshot.context("Missing safety snapshot")?,
        changed: result.changed,
    })
}
pub(in crate::workfile) fn command(lib: &Library, args: &Value) -> Result<Value> {
    let mut lib = lib.clone();
    if let Some(id) = args["projectId"].as_str() {
        lib.bind(&directory_id(&lib.0)?, id)?;
    }
    let required = |name: &str| args[name].as_str().with_context(|| format!("Missing {name}"));
    match required("op")? {
        "proposals" => Ok(serde_json::to_value(list(&lib)?)?),
        "propose" => Ok(serde_json::to_value(match required("kind")? {
            "generateBalance" => generate(
                &lib,
                crate::routing::resolve(&crate::routing::Settings::load()?, 0, false),
                None,
                required("file")?,
                required("prompt")?,
            )?,
            "balance" => propose_balance(&lib, required("label")?, &args["edits"])?,
            "draft" => propose_draft(&lib, None)?,
            _ => bail!("Expected balance or draft"),
        })?),
        "review" => Ok(serde_json::to_value(review(&lib, required("id")?)?)?),
        "accept" => {
            Ok(serde_json::to_value(accept(&lib, required("id")?, required("expectedRevision")?)?)?)
        }
        "reject" => {
            let id = required("id")?;
            reject(&lib, id)?;
            Ok(json!({"rejected":id}))
        }
        _ => bail!("Unknown proposal operation"),
    }
}
