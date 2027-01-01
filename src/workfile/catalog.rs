//! Read-only project catalog. No JS from a project is evaluated here.
//! The editor and the public CLI consume exactly the same result.
mod links;
#[cfg(test)]
mod tests;
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialOrd, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Project,
    Script,
    Content,
    Image,
    Model,
    Audio,
    Other,
}

fn classify(name: &str) -> Kind {
    if !name.contains('/') && !name.contains('.') {
        return Kind::Other;
    }
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "op" | "glb" | "gltf" => Kind::Model,
        "png" | "jpg" | "jpeg" | "webp" | "svg" => Kind::Image,
        "mp3" | "m4a" | "ogg" | "wav" => Kind::Audio,
        "js" | "mjs" | "ts" | "wgsl" | "glsl" => Kind::Script,
        "json" if name.starts_with("content/") => Kind::Content,
        "json" | "md" | "txt" if !name.contains('/') => Kind::Project,
        _ => Kind::Other,
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialOrd, PartialEq, Serialize)]
pub struct Link {
    pub path: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub id: String,
    pub path: String,
    pub kind: Kind,
    pub bytes: u64,
    pub revision: String,
    pub dependencies: BTreeSet<Link>,
    pub used_by: BTreeSet<Link>,
}

#[derive(Debug, Serialize)]
pub struct Issue {
    pub level: &'static str,
    pub code: &'static str,
    pub file: String,
    pub detail: String,
}

// Metadata can choose from known operations, never a binary or shell command.
#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    Design,
    Assets,
    Images,
    Models,
    Battle,
    Script,
    Station,
    Survival,
    World,
    Story,
    Gallery,
}

impl Module {
    fn available(manifest: &Manifest, game: &str, maps: bool) -> (Vec<Self>, Vec<String>) {
        use Module::*;
        let mut enabled = vec![Design, Assets, Images, Models];
        let mut unknown = vec![];
        for name in &manifest.modules {
            let (module, relevant) = match name.as_str() {
                "design" | "assets" | "images" | "models" => continue,
                "station" => (Station, game == "script" && maps),
                "script" => (Script, game == "script"),
                "battle" => (Battle, matches!(game, "empty" | "gallery" | "battle")),
                "survival" => (Survival, game == "survival"),
                "story" => (Story, game == "story"),
                "world" => (World, game == "world"),
                "gallery" => (Gallery, game == "gallery"),
                _ => {
                    unknown.push(name.clone());
                    continue;
                }
            };
            if relevant {
                enabled.push(module);
            }
        }
        // A new empty project needs an authoring route before it has a game.
        if matches!(game, "empty" | "gallery" | "battle") && !enabled.contains(&Battle) {
            enabled.push(Battle);
        }
        (enabled, unknown)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub project_id: String,
    pub kind: String,
    pub modules: Vec<Module>,
    pub issues: Vec<Issue>,
    pub total_bytes: u64,
    pub files: Vec<Resource>,
}

struct Builder {
    files: BTreeMap<String, Resource>,
    issues: Vec<Issue>,
    reported: HashSet<(String, &'static str, String)>,
    aliases: BTreeMap<(Kind, String), String>,
}

impl Builder {
    fn report(&mut self, level: &'static str, code: &'static str, file: &str, detail: impl Into<String>) {
        let detail = detail.into();
        if self.issues.len() >= 512 {
            if self.issues.len() == 512 {
                self.issues.push(Issue {
                    level: "warning",
                    code: "truncated",
                    file: FILE.into(),
                    detail: "512".into(),
                });
            }
            return;
        }
        if self.reported.insert((file.to_string(), code, detail.clone())) {
            self.issues.push(Issue { level, code, file: file.into(), detail });
        }
    }
    fn link(&mut self, from: &str, path: &str, role: &str) {
        if !self.files.contains_key(from) || path.is_empty() || path == from {
            return;
        }
        if let Some(target) = self.files.get_mut(path) {
            target.used_by.insert(Link { path: from.into(), role: role.into() });
        } else {
            self.report("error", "missing", from, path);
        }
        self.files
            .get_mut(from)
            .unwrap()
            .dependencies
            .insert(Link { path: path.into(), role: role.into() });
    }
}

pub fn scan(lib: &Library) -> Result<Catalog> {
    check_root(lib)?;
    let folder = directory_id(&lib.0)?;
    let meta = manifest(lib)?.context("Upgrade the project to use the workbench index")?;
    let mut b = Builder {
        files: BTreeMap::new(),
        issues: vec![],
        reported: HashSet::new(),
        aliases: BTreeMap::new(),
    };
    let mut total_bytes = 0u64;
    for (name, revision) in transfer::project_sources(lib, false)? {
        let path = name.to_str().context("UTF-8 filenames required")?.replace('\\', "/");
        let attrs = lib.0.join(&name).symlink_metadata()?;
        ensure!(attrs.is_file(), "Project changed. Refresh the index.");
        let bytes = attrs.len();
        total_bytes = total_bytes.checked_add(bytes).context("Project too large")?;
        let kind = classify(&path);
        let id = digest(format!("{}\0{path}", meta.project_id).as_bytes());
        b.files.insert(
            path.clone(),
            Resource {
                id,
                path,
                kind,
                bytes,
                revision,
                dependencies: BTreeSet::new(),
                used_by: BTreeSet::new(),
            },
        );
    }
    let kind = match inspect(lib) {
        Ok(v) => v["kind"].as_str().unwrap_or("unknown").to_string(),
        Err(e) => {
            b.report("error", "invalid", ENTRY, format!("{e:#}"));
            "unknown".into()
        }
    };
    b.relationships(lib);
    let (modules, unsupported) = Module::available(&meta, &kind, crate::portable::has_maps(lib));
    for name in unsupported {
        b.report("warning", "unknownModule", FILE, name);
    }
    b.issues.sort_by_key(|i| match i.level {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    });
    verify_identity(lib, &folder, Some(&meta.project_id))?;
    ensure!(manifest(lib)?.as_ref() == Some(&meta), "Project changed during indexing");
    Ok(Catalog {
        project_id: meta.project_id,
        kind,
        modules,
        issues: b.issues,
        total_bytes,
        files: b.files.into_values().collect(),
    })
}
