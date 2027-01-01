//! The opt-in workbench format. Reading an active game never executes project JS,
//! reads credentials, writes a lock, or infers gameplay from a changed brief.
pub mod catalog;
pub mod history;
mod identity;
pub mod manage;
pub(crate) use identity::{directory_id, verify_identity};
#[cfg(test)]
mod tests;
mod transfer;

use crate::{
    battle,
    design::{self, Plan},
    library::{self, Library, atomic},
    play::Game,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

const FILE: &str = "nova.json";
const ENTRY: &str = "game.json";
const FORMAT: &str = "op-nova-game-v1";
const SCRIPT: &str = "scripts/main.js";
const SCHEMA: u32 = 1;
const ALL: &[&str] = &["macos", "windows", "linux", "android", "ios", "ios-sim", "web", "wechat"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub project_id: String,
    pub name: String,
    pub version: String,
    pub engine_version: String,
    pub dimension: String,
    pub entry: String,
    pub runtime: String,
    pub targets: Vec<String>,
    pub modules: Vec<String>,
    pub save_version: u32,
}

pub(crate) fn identifier(value: &str) -> bool {
    (1..=80).contains(&value.len())
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

impl Manifest {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == SCHEMA,
            "nova.json schemaVersion {} unsupported (expected {SCHEMA})",
            self.schema_version
        );
        ensure!(
            identifier(&self.project_id) && crate::play::valid(&self.name, 120),
            "nova.json projectId / name"
        );
        semver::Version::parse(&self.version).context("nova.json version")?;
        semver::Version::parse(&self.engine_version).context("nova.json engineVersion")?;
        ensure!(self.entry == ENTRY && self.save_version > 0, "nova.json entry / saveVersion");
        ensure!(
            matches!(self.dimension.as_str(), "2D" | "3D")
                && matches!(self.runtime.as_str(), "auto" | "web" | "native" | "survival"),
            "nova.json dimension / runtime"
        );
        let unique = |items: &[String]| {
            !items.is_empty() && items.iter().collect::<HashSet<_>>().len() == items.len()
        };
        ensure!(
            unique(&self.targets) && self.targets.iter().all(|t| ALL.contains(&t.as_str())),
            "nova.json targets"
        );
        ensure!(unique(&self.modules) && self.modules.iter().all(|s| identifier(s)), "nova.json modules");
        Ok(())
    }
    pub fn allows(&self, target: &str) -> bool {
        self.targets.iter().any(|s| s == target)
    }
}

pub fn canonical(path: &Path) -> Result<PathBuf> {
    #[cfg(windows)]
    let path = dunce::canonicalize(path)?;
    #[cfg(not(windows))]
    let path = path.canonicalize()?;
    Ok(path)
}

pub fn present(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
        Ok(_) => Ok(true),
    }
}

// Callers supply format constants, never a path parsed from project metadata.
fn read(lib: &Library, name: &str, limit: u64) -> Result<Vec<u8>> {
    let path = lib.0.join(name);
    if name == SCRIPT {
        ensure!(lib.0.join("scripts").symlink_metadata()?.is_dir(), "scripts must be a local directory");
    }
    let meta = path.symlink_metadata().with_context(|| format!("Missing {name}"))?;
    ensure!(meta.is_file() && meta.len() <= limit, "Invalid or oversized {name}");
    let mut data = Vec::new();
    fs::File::open(&path)?.take(limit + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= limit, "Oversized {name}");
    Ok(data)
}

pub fn manifest(lib: &Library) -> Result<Option<Manifest>> {
    if !present(&lib.0.join(FILE))? {
        if present(&lib.0.join(ENTRY))?
            && let Ok(data) = read(lib, ENTRY, 2 * 1024 * 1024)
            && let Ok(v) = serde_json::from_slice::<Value>(&data)
            && v["format"] == FORMAT
        {
            bail!("Missing nova.json for a workbench project");
        }
        return Ok(None);
    }
    let data = read(lib, FILE, 64 * 1024)?;
    let manifest: Manifest = serde_json::from_slice(&data).context("nova.json")?;
    manifest.validate()?;
    Ok(Some(manifest))
}

pub fn check_root(lib: &Library) -> Result<()> {
    check_directories(lib)?;
    history::ensure_ready(lib)?;
    manifest(lib)?;
    Ok(())
}
fn check_directories(lib: &Library) -> Result<()> {
    for dir in [".forge", ".forge/references"] {
        let path = lib.0.join(dir);
        if present(&path)? {
            ensure!(path.symlink_metadata()?.is_dir(), "Invalid project folder {dir}");
        }
    }
    let path = lib.0.join(".forge.lock");
    if present(&path)? {
        ensure!(path.symlink_metadata()?.is_file(), "Invalid .forge.lock");
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    format: String,
    title: String,
    pitch: String,
    game: Option<Value>,
    #[serde(default)]
    art: BTreeMap<String, String>,
    #[serde(default)]
    brief_hash: String,
    #[serde(default)]
    plan_hash: Option<String>,
    #[serde(default)]
    superseded: BTreeMap<String, String>,
}

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn brief_hash(lib: &Library) -> Result<String> {
    let refs = crate::references::list(lib)?.into_iter().map(|r| r.id).collect::<Vec<_>>();
    Ok(digest(&serde_json::to_vec(&(design::brief(lib)?, design::preference(lib), refs))?))
}
fn plan_hash(plan: &Plan) -> Result<String> {
    Ok(digest(&serde_json::to_vec(plan)?))
}

#[derive(Clone, Debug)]
pub struct Active {
    pub meta: Manifest,
    pub plan: Plan,
    entry: Entry,
}
impl Active {
    pub fn effective_game(&self, lib: &Library) -> Result<Option<Game>> {
        match (&self.plan.game, self.meta.runtime.as_str()) {
            (None, "survival") => Ok(None),
            (Some(Game::Battle { .. }) | None, _) => {
                Ok(crate::project::authored(lib)?.map(|rules| Game::Battle { rules: Box::new(rules) }))
            }
            _ => Ok(self.plan.game.clone()),
        }
    }
    pub fn art(&self) -> &BTreeMap<String, String> {
        &self.entry.art
    }
    pub fn changed(&self, lib: &Library) -> Result<bool> {
        if self.entry.brief_hash != brief_hash(lib)? {
            return Ok(true);
        }
        let draft = design::read_plan(lib, &design::brief(lib)?);
        Ok(draft.as_ref().map(plan_hash).transpose()? != self.entry.plan_hash)
    }
    pub fn uses_web(&self, lib: &Library) -> bool {
        self.meta.runtime == "web"
            || (self.meta.runtime == "auto" && lib.0.join("web.json").symlink_metadata().is_ok())
    }
    pub fn accepts(&self, plan: &Plan) -> Result<bool> {
        Ok(self.entry.plan_hash.as_ref() == Some(&plan_hash(plan)?))
    }
    pub fn bind(mut self, lib: &Library, slot: &str, file: &str) -> Result<()> {
        self.entry.art.insert(slot.into(), file.into());
        atomic(&lib.0.join(ENTRY), &serde_json::to_vec_pretty(&self.entry)?)
    }
    // AI-generated combat is a proposal. Only a deliberate manual edit to the
    // battle lab can replace the playable draft used by F5.
    pub fn propose_battle(
        &self,
        lib: &Library,
        brief: &str,
        before: Option<&battle::Rules>,
        rules: &battle::Rules,
    ) -> Result<PathBuf> {
        rules.validate(lib)?;
        let _lock = lib.lock()?;
        ensure!(
            design::brief(lib)? == brief && Some(&battle::current(lib)?) == before,
            "Battle or brief changed"
        );
        ensure!(manifest(lib)?.as_ref() == Some(&self.meta), "Project changed");
        let dir = lib.0.join(".forge/proposals");
        check_root(lib)?;
        if !present(&dir)? {
            fs::create_dir(&dir)?;
        }
        ensure!(dir.symlink_metadata()?.is_dir(), "Invalid proposal directory");
        let dest = dir.join(format!("{}-battle.json", library::stamp()));
        let data = json!({"projectId":self.meta.project_id,"kind":"battle","briefHash":brief_hash(lib)?,
            "before":before,"rules":rules});
        atomic(&dest, &serde_json::to_vec_pretty(&data)?)?;
        Ok(dest)
    }
    pub fn resume_battle(mut self, lib: &Library, file: &str) -> Result<()> {
        if self.entry.superseded.remove(file).is_some() {
            atomic(&lib.0.join(ENTRY), &serde_json::to_vec_pretty(&self.entry)?)?;
        }
        Ok(())
    }
    pub fn battle(&self, lib: &Library, file: &str) -> Result<Option<battle::Rules>> {
        if let Some(hash) = self.entry.superseded.get(file)
            && present(&lib.0.join(file))?
            && &digest(&read(lib, file, 100000)?) == hash
        {
            return Ok(None);
        }
        battle::read(lib, file)
    }
}

pub fn active(lib: &Library) -> Result<Option<Active>> {
    let Some(meta) = manifest(lib)? else { return Ok(None) };
    let entry: Entry = serde_json::from_slice(&read(lib, ENTRY, 2 * 1024 * 1024)?).context("game.json")?;
    ensure!(entry.format == FORMAT, "game.json format");
    ensure!(crate::play::valid(&entry.title, 128) && entry.pitch.len() < 1800, "game.json title / pitch");
    for (slot, file) in &entry.art {
        ensure!(crate::project::valid_role(slot), "game.json invalid art role {slot}");
        library::check(file)?;
    }
    let game = if let Some(mut value) = entry.game.clone() {
        if value["kind"] == "script" {
            let object = value.as_object_mut().context("game.json game")?;
            ensure!(
                object.remove("script").as_ref().and_then(Value::as_str) == Some(SCRIPT)
                    && !object.contains_key("code"),
                "game.json requires scripts/main.js"
            );
            let source = String::from_utf8(read(lib, SCRIPT, 512 * 1024)?).context(SCRIPT)?;
            object.insert("code".into(), source.into());
        }
        let game: Game = serde_json::from_value(value).context("game.json game")?;
        if let Game::Script { program } = &game {
            program.check()?;
        }
        Some(game)
    } else {
        None
    };
    if meta.runtime == "web" {
        ensure!(
            matches!(game, Some(Game::Script { .. })) && meta.allows("web"),
            "Web runtime requires a script and the Web target"
        );
    }
    if meta.runtime == "survival" {
        ensure!(game.is_none(), "survival runtime cannot also define a game");
        let _: crate::survival::Config =
            serde_json::from_slice(&read(lib, "survival.json", 65536)?).context("survival.json")?;
    }
    let plan = Plan { title: entry.title.clone(), pitch: entry.pitch.clone(), game, tasks: Vec::new() };
    Ok(Some(Active { meta, entry, plan }))
}

fn kind(game: Option<&Game>) -> &'static str {
    match game {
        Some(Game::Script { .. }) => "script",
        Some(Game::World { .. }) => "world",
        Some(Game::Story { .. }) => "story",
        Some(Game::Battle { .. }) => "battle",
        None => "empty",
    }
}

// No Library::open here. Inspection and the source half of upgrades must even work
// on a read-only volume. Avoid running project scripts while identifying a folder.
pub fn inspect(lib: &Library) -> Result<Value> {
    check_root(lib)?;
    if let Some(active) = active(lib)? {
        let effective = active.effective_game(lib)?;
        let game = if active.meta.runtime == "survival" {
            "survival"
        } else if effective.is_none() && !lib.list()?.is_empty() {
            "gallery"
        } else {
            kind(effective.as_ref())
        };
        return Ok(json!({"format":"workbench","project":lib.0,"manifest":active.meta,
            "kind":game,"title":active.plan.title,"draftChanged":active.changed(lib)?}));
    }
    let old = transfer::legacy(lib)?;
    Ok(json!({"format":if old.recognized {"legacy"}else{"unknown"},"project":lib.0,"kind":old.kind,
        "title":old.title,"dimension":design::dimension(lib),"draftChanged":old.stale}))
}

pub fn command(path: &Path, args: &Value) -> Result<Value> {
    ensure!(
        args.is_object() && args.get("op").is_none_or(Value::is_string),
        "Expected a project operation"
    );
    for key in ["name", "template", "destination", "projectId"] {
        ensure!(args.get(key).is_none_or(Value::is_string), "Expected string for {key}");
    }
    if args["op"] == "create" {
        return manage::create(path, args["template"].as_str().unwrap_or("blank"), args["name"].as_str());
    }
    let lib = Library::at(canonical(path)?);
    ensure!(lib.0.is_dir(), "Expected a project folder");
    match args["op"].as_str().unwrap_or("inspect") {
        "inspect" => inspect(&lib),
        "index" => Ok(serde_json::to_value(catalog::scan(&lib)?)?),
        "history" | "snapshot" | "diff" | "restore" | "recover" => history::command(&lib, args),
        "rename" => manage::rename(
            &lib,
            args["name"].as_str().context("Missing name")?,
            args["projectId"].as_str(),
            None,
        ),
        "upgrade" | "duplicate" | "backup" => {
            let dest = Path::new(args["destination"].as_str().context("Missing destination")?);
            manage::copy(&lib, dest, args["op"].as_str().unwrap(), args["name"].as_str())
        }
        _ => bail!("Unknown project operation"),
    }
}
