//! Local project management shared by the CLI and the project center.
use super::*;
use crate::{demo, i18n::tr};

pub const TEMPLATES: [&str; 6] = ["blank", "2D", "3D", "station", "survival", "harbor"];

fn name_for(dest: &Path, supplied: Option<&str>) -> Result<String> {
    let name = supplied.or_else(|| dest.file_name()?.to_str()).unwrap_or("").trim();
    ensure!(
        crate::play::valid(name, 80),
        tr("请填写 1 至 80 个字符的项目名", "Enter a project name of 1–80 characters")
    );
    Ok(name.into())
}

fn set_name(lib: &Library, meta: &mut Manifest, name: String) -> Result<()> {
    meta.name = name;
    meta.validate()?;
    atomic(&lib.0.join(FILE), &serde_json::to_vec_pretty(meta)?)
}

pub fn rename(lib: &Library, name: &str, expected: Option<&str>, directory: Option<&str>) -> Result<Value> {
    check_root(lib)?;
    let title = name_for(&lib.0, Some(name))?;
    let load = || manifest(lib)?.context(tr("请先升级旧项目", "Upgrade the legacy project first"));
    let before = load()?;
    let folder = directory_id(&lib.0)?;
    ensure!(
        directory.is_none_or(|d| d == folder) && expected.is_none_or(|v| before.project_id == v),
        tr("项目已更换，请刷新", "Project changed. Refresh first.")
    );
    let _lock = lib.lock_current(&folder, Some(&before.project_id))?;
    let mut meta = load()?;
    ensure!(before == meta, tr("项目已更换，请刷新", "Project changed. Refresh first."));
    let mut report = inspect(lib)?;
    verify_identity(lib, &folder, Some(&before.project_id))?;
    set_name(lib, &mut meta, title)?;
    report["manifest"] = json!(meta);
    Ok(report)
}

pub fn copy(lib: &Library, dest: &Path, operation: &str, name: Option<&str>) -> Result<Value> {
    let (_, report) = match operation {
        "upgrade" => transfer::upgrade(lib, dest)?,
        "duplicate" => {
            let title = name_for(dest, name)?;
            transfer::copy_sources(lib, dest, move |stage| {
                let mut meta =
                    manifest(stage)?.context(tr("旧项目请先升级", "Upgrade the legacy project first"))?;
                meta.project_id = library::stamp();
                set_name(stage, &mut meta, title)
            })?
        }
        "backup" => transfer::copy_sources(lib, dest, |_| Ok(()))?,
        _ => bail!("Unknown copy operation"),
    };
    Ok(report)
}

pub fn create(dest: &Path, template: &str, name: Option<&str>) -> Result<Value> {
    ensure!(TEMPLATES.contains(&template), "Unknown template {template}");
    let path = transfer::destination(dest)?;
    let title = name_for(&path, name)?;
    let parent = path.parent().context("Missing destination parent")?;
    let stage = parent.join(format!(".nova-new-{}", library::stamp()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<Value> {
        let lib = match template {
            "station" => demo::station(&stage)?,
            "harbor" => Library::open(&stage.join("project"), false)?,
            "2D" | "3D" => demo::create(&stage, template == "2D")?,
            "blank" | "survival" => {
                let lib = Library::open(&stage.join("project"), false)?;
                atomic(&lib.0.join(design::BRIEF), b"")?;
                if template == "survival" {
                    atomic(
                        &lib.0.join("survival.json"),
                        &serde_json::to_vec_pretty(&crate::survival::Config::default())?,
                    )?;
                }
                lib
            }
            _ => unreachable!(),
        };
        let mut old = if template == "harbor" {
            transfer::Legacy::template(title.clone(), demo::harbor(&lib)?)
        } else {
            transfer::legacy(&lib)?
        };
        if matches!(template, "blank" | "survival") {
            old.title = title.clone();
        }
        transfer::initialize(&lib, old, design::dimension(&lib))?;
        let mut meta = manifest(&lib)?.context("Missing nova.json")?;
        set_name(&lib, &mut meta, title)?;
        let mut report = inspect(&lib)?;
        report["project"] = serde_json::to_value(&path)?;
        transfer::publish_new(&lib.0, &path)?;
        Ok(report)
    })();
    let _ = fs::remove_dir_all(&stage);
    result
}
