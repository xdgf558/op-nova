//! Codex supplies data only. A bundled, fixed Blender script owns the scene and both output paths.
use crate::{i18n::tr, tools};
use anyhow::{Context, Result, ensure};
use op_editor_core::model3d::{MAX_PARTS, Model3d};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const NAME: &str = "Blender + Codex";

pub fn executable() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("STATION_CAT_BLENDER") {
        return Some(PathBuf::from(path)).filter(|p| p.is_absolute() && tools::executable(p));
    }
    #[cfg(target_os = "macos")]
    for root in [crate::library::home().join("Applications"), PathBuf::from("/Applications")] {
        let app = root.join("Blender.app/Contents/MacOS/Blender");
        if app.is_absolute() && tools::executable(&app) {
            return Some(app);
        }
    }
    let path = tools::find_bin("blender");
    (path.is_absolute() && tools::executable(&path)).then_some(path)
}

fn recipe(mut v: Value) -> Result<(String, Model3d)> {
    let invalid = tr("请提供模型名称和静态部件列表", "Expected a model name and static parts");
    let obj = v.as_object_mut().context(invalid)?;
    let name = obj.remove("name").context(invalid)?;
    let name = name.as_str().context(invalid)?;
    crate::library::check(name)?;
    ensure!(!name.contains(':') && !name.chars().any(char::is_control), invalid);
    let parts = obj.get("parts").and_then(Value::as_array).context(invalid)?;
    ensure!(obj.len() == 1 && (1..=MAX_PARTS).contains(&parts.len()), invalid);
    for part in parts {
        ensure!(
            part.as_object().context(invalid)?.keys().all(|key| matches!(
                key.as_str(),
                "id" | "kind" | "at" | "size" | "rotate" | "color" | "metallic" | "roughness" | "emission"
            )),
            invalid
        );
    }
    let spec: Model3d = serde_json::from_value(v)?;
    spec.validate().map_err(anyhow::Error::msg)?;
    Ok((name.to_owned(), spec))
}

pub fn build(binary: &Path, folder: &Path, answer: Value) -> Result<tools::Product> {
    let (name, spec) = recipe(answer)?;
    let dir = folder.join("Blender");
    fs::create_dir(&dir)?;
    fs::write(dir.join("parts.json"), serde_json::to_vec(&spec.parts)?)?;
    fs::write(dir.join("build.py"), include_str!("../scripts/blender-model.py"))?;
    let mut cmd = Command::new(binary);
    cmd.args([
        "--background",
        "--factory-startup",
        "--offline-mode",
        "--disable-autoexec",
        "--threads",
        "2",
        "--python-exit-code",
        "1",
        "--python",
        "build.py",
    ]);
    tools::invoke(cmd, &dir, String::new(), None, None, false)?;
    let blend = dir.join("model.blend");
    let glb = dir.join("model.glb");
    ensure!(
        [(&blend, u64::MAX), (&glb, 64 * 1024 * 1024)].iter().all(|(p, max)| {
            p.symlink_metadata().is_ok_and(|m| m.is_file() && (1..=*max).contains(&m.len()))
        }),
        tr_format!(
            "Blender 输出不完整或过大，查看 {}",
            "Missing or oversized Blender output. See {}",
            dir.display()
        )
    );
    crate::imported::load(&fs::read(&glb)?)?;
    Ok(tools::Product::Blender { name, glb, blend })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_only_validated_static_parts() {
        let sample = json!({"name":"Drone","parts":[{"id":"wing","kind":"box","metallic":0.6}]});
        assert_eq!(recipe(sample.clone()).unwrap().1.parts[0].metallic, 0.6);
        for bad in [
            json!({"name":"Drone"}),
            json!({"name":"Drone","parts":[]}),
            json!({"name":"../Drone","parts":sample["parts"]}),
            json!({"name":"Drone","parts":sample["parts"],"file":"model.glb"}),
            json!({"name":"Drone","parts":sample["parts"],"python":"import os"}),
            json!({"name":"Drone","parts":[{"id":"x","kind":"sphere","hidden":true}]}),
            json!({"name":"Drone","parts":[{"id":"x","kind":"cone","size":[0,1,1]}]}),
            json!({"name":"Drone","parts":[{"id":"x","kind":"box","color":"red"}]}),
            json!({"name":"Drone","parts":[{"id":"x","kind":"sphere","metallic":1.1}]}),
        ] {
            assert!(recipe(bad.clone()).is_err(), "{bad}");
        }
    }
}
