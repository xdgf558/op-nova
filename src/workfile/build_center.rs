//! Read-only diagnostics, verified source copies and local build records.
//! Production exporters are shared with the original desktop and CLI.
use super::*;
use crate::{i18n::tr, package};
mod output;
mod preflight;
mod stage;
#[cfg(test)]
mod tests;
pub use output::{Build, History, history, verify};
pub use preflight::{Preflight, Target, preflight};

const FORMAT_ID: &str = "op-nova-build-v1";
const HOST: &str = std::env::consts::OS;

fn changed() -> &'static str {
    tr("工程已变化，请刷新后重新打包", "Project changed. Refresh before building.")
}
fn pin(lib: &Library, expected: Option<&str>) -> Result<Library> {
    let mut pinned = lib.clone();
    pinned.verify_opened()?;
    let dir = directory_id(&lib.0)?;
    let meta = manifest(lib)?.context(tr("请先升级工程副本", "Upgrade a project copy first"))?;
    ensure!(expected.is_none_or(|e| e == meta.project_id), changed());
    pinned.bind(&dir, &meta.project_id)?;
    Ok(pinned)
}
fn source_hash(files: &transfer::SourceSet) -> Result<String> {
    let normalized = files
        .iter()
        .map(|(p, rev)| Ok((p.to_str().context("Non-UTF8 path")?.replace('\\', "/"), rev)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    Ok(digest(&serde_json::to_vec(&normalized)?))
}

pub(super) fn command(lib: &Library, args: &Value) -> Result<Value> {
    let pinned = pin(lib, args["projectId"].as_str())?;
    match args["op"].as_str() {
        Some("preflight") => Ok(serde_json::to_value(preflight(&pinned)?)?),
        Some("builds") => Ok(serde_json::to_value(history(&pinned)?)?),
        Some("verifyBuild") => {
            let id = args["id"].as_str().context("Missing build id")?;
            let path = verify(&pinned, id, None)?;
            Ok(json!({"id":id, "path":path, "verified":true}))
        }
        _ => bail!("Invalid build operation"),
    }
}

#[derive(Default)]
pub struct Options<'a> {
    pub name: Option<&'a str>,
    pub appid: Option<&'a str>,
    pub expected_revision: Option<&'a str>,
    pub project_id: Option<&'a str>,
    pub survival: Option<&'a crate::survival::Config>,
}

pub fn export(lib: &Library, target: &str, options: Options<'_>) -> Result<Value> {
    let lib = pin(lib, options.project_id)?;
    let report = preflight(&lib)?;
    ensure!(options.expected_revision.is_none_or(|v| v == report.revision), changed());
    let item = report.targets.iter().find(|entry| entry.target == target).context("Unknown target")?;
    if let Some(reason) = &item.problem {
        bail!("{reason}");
    }
    if let Some(name) = options.name {
        ensure!(crate::play::valid(name, 120), tr("应用名无效", "Invalid app name"));
    }
    let stage = stage::Stage::copy(&lib, &report)?;
    // Any edits outside the editor's lock must either fail verification or
    // leave the complete source revision intact. Never build from a live tree.
    let mut info = if let Some(cfg) = options.survival {
        ensure!(report.kind == "survival" && target == HOST, "Invalid survival preview");
        let path = crate::star_pack::assemble(&stage.lib, cfg)?;
        let mut result = json!({"path":path,"target":target,"survival":true});
        if json!(cfg) != json!(crate::survival::Config::load(&stage.lib)?) {
            result["settings"] = json!(cfg);
        }
        result
    } else {
        package::assemble(&stage.lib, target, options.name, options.appid)?
    };
    stage.check(&report)?;
    output::publish(&lib, &report, item, &stage.lib.0, &mut info)?;
    Ok(info)
}
