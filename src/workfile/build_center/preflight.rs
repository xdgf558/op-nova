use super::*;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub target: &'static str,
    pub label: &'static str,
    pub enabled: bool,
    pub ready: bool,
    pub problem: Option<String>,
    pub note: &'static str,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preflight {
    pub project_id: String,
    pub name: String,
    pub version: String,
    pub engine_version: &'static str,
    pub title: String,
    pub dimension: String,
    pub kind: String,
    pub source_hash: String,
    pub revision: String,
    pub file_count: usize,
    pub bytes: u64,
    pub draft_changed: bool,
    pub issues: Vec<catalog::Issue>,
    pub targets: Vec<Target>,
    #[serde(skip)]
    pub(super) files: transfer::SourceSet,
}

fn prerequisites(lib: &Library, active: &Active, kind: &str) -> Result<()> {
    output::root(lib, false)?;
    match kind {
        "empty" => bail!(tr(
            "先制作玩法、应用战斗或导入素材",
            "Create a game, apply a battle or import assets first."
        )),
        "battle" => {
            let applied = battle::applied(lib)?;
            ensure!(
                applied.is_some() && applied == crate::project::authored(lib)?,
                tr("请先在战斗页应用当前脚本", "Apply the current battle before exporting")
            );
            ensure!(
                !applied.context("Missing battle")?.compile()?.path.is_empty(),
                tr("战斗没有通关路径", "No winning battle path")
            );
        }
        "script" | "story" | "world" => {
            // Script validation executes JS. Only the data-only variants
            // can reuse their full reachability checks during preflight.
            if let Some(game @ (Game::Story { .. } | Game::World { .. })) = &active.plan.game {
                game.validate(lib)?;
            }
            let entries = lib.list()?;
            for file in active.art().values() {
                ensure!(
                    entries.iter().any(|e| &e.file == file),
                    tr_format!("缺少绑定素材 {file}", "Missing bound asset {file}")
                );
            }
            if kind == "script" {
                crate::audio::Bank::discover(lib)?;
            }
        }
        "survival" => {
            crate::survival::Config::load(lib)?;
        }
        "gallery" => ensure!(!lib.list()?.is_empty(), tr("请先添加素材", "Add an asset first")),
        _ => bail!(tr("请检查游戏入口和内容", "Check the game entry and content")),
    }
    Ok(())
}

// Query the selected developer directory once. Running xcrun for each
// target here would also launch xcodebuild during Web-only exports.
fn developer_dir() -> Option<PathBuf> {
    let out = std::process::Command::new("/usr/bin/xcode-select").arg("-p").output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(PathBuf::from(std::str::from_utf8(&out.stdout).ok()?.trim()))
}
fn has_sdk(selected: &Path, target: &str) -> bool {
    let name = match target {
        "macos" => "MacOSX",
        "ios-sim" => "iPhoneSimulator",
        _ => "iPhoneOS",
    };
    let path = format!("Platforms/{name}.platform/Developer/SDKs/{name}.sdk");
    selected.join(path).is_dir() || (target == "macos" && selected.join("SDKs/MacOSX.sdk").is_dir())
}
fn platform(
    lib: &Library,
    active: &Active,
    kind: &str,
    target: &str,
    common: &Result<()>,
    selected: &std::sync::OnceLock<Option<PathBuf>>,
    files: &transfer::SourceSet,
) -> Result<()> {
    ensure!(
        active.meta.allows(target),
        tr("工程未在 nova.json 中启用此目标", "Target disabled in nova.json")
    );
    ensure!(
        package::TARGETS.contains(&target),
        tr("请使用 macOS 编辑器打包此目标", "Build this target on macOS")
    );
    if matches!(kind, "story" | "world" | "survival" | "script") && !(kind == "script" && target == "web") {
        ensure!(
            target == HOST,
            tr("此玩法的桌面包需在目标系统上生成", "Build the desktop game on the target OS.")
        );
    }
    if let Err(e) = common {
        bail!("{e:#}");
    }
    if let Some(Game::Script { program }) = &active.plan.game
        && target == "web"
    {
        crate::portable::check_web(lib, program, |path| files.contains_key(path))?;
    }
    if matches!(kind, "battle" | "gallery") {
        match target {
            "android" => {
                crate::android::check_tools()?;
            }
            "windows" | "linux" => crate::native_export::check_player(target == "linux")?,
            "macos" | "ios" | "ios-sim" => {
                let sdk = package::apple_sdk(target);
                let found = Path::new("/usr/bin/xcrun").is_file()
                    && selected
                        .get_or_init(developer_dir)
                        .as_deref()
                        .is_some_and(|dir| has_sdk(dir, target));
                ensure!(
                    found,
                    tr_format!("请安装并选择包含 {sdk} SDK 的 Xcode", "Select Xcode with the {sdk} SDK")
                );
            }
            _ => (),
        }
    }
    Ok(())
}
fn note(kind: &str, target: &str) -> &'static str {
    if matches!(kind, "story" | "world" | "survival" | "script")
        && target != HOST
        && !(kind == "script" && target == "web")
    {
        return tr(
            "此类玩法仅支持本机桌面原型，脚本另支持 Web。",
            "Use the host desktop for prototypes. Scripts can also target Web.",
        );
    }
    match (kind, target) {
        ("script", "web") => tr("导出前会运行脚本探测。", "The exporter will probe the script."),
        ("script", _) => {
            tr("本机原型不包含 Web 扩展或内容包。", "Native prototypes omit Web extensions and packs.")
        }
        (_, "wechat") => {
            tr("生成小程序工程，打包时检查体积。", "Mini Program size is checked at build time.")
        }
        (_, "android") => tr("仅供测试，使用调试签名。", "Debug signing for testing only."),
        (_, "ios") => tr("需安装对应 SDK，真机包未签名。", "Requires the device SDK. The IPA is unsigned."),
        (_, "ios-sim") => tr("需安装 iOS 模拟器 SDK。", "Requires the iOS simulator SDK."),
        (_, "macos") => tr("使用本机临时签名。", "Uses local ad hoc signing."),
        _ => tr("生成独立试玩包。", "Creates a standalone test build."),
    }
}
pub fn preflight(lib: &Library) -> Result<Preflight> {
    let lib = pin(lib, None)?;
    let dir = directory_id(&lib.0)?;
    let index = catalog::scan(&lib)?;
    let files: transfer::SourceSet =
        index.files.into_iter().map(|f| (PathBuf::from(f.path), f.revision)).collect();
    let hash = source_hash(&files)?;
    let revision = digest(&serde_json::to_vec(&(&dir, &index.project_id, &hash))?);
    let active = active(&lib)?.context("Missing workbench entry")?;
    let meta = &active.meta;
    let common = prerequisites(&lib, &active, &index.kind);
    let prototype = matches!(index.kind.as_str(), "script" | "story" | "world" | "survival");
    let mut targets = Vec::new();
    let selected = std::sync::OnceLock::new();
    for &target in ALL {
        let label = if prototype && target == HOST {
            package::Action::Desktop.label()
        } else {
            match target {
                "macos" => "macOS  ·  .app",
                "ios" => "iOS  ·  .ipa",
                "ios-sim" => tr("iOS 模拟器  ·  .app", "iOS Simulator  ·  .app"),
                _ => package::Action::Export(target).label(),
            }
        };
        let problem = platform(&lib, &active, &index.kind, target, &common, &selected, &files)
            .err()
            .map(|e| format!("{e:#}"));
        targets.push(Target {
            target,
            label,
            enabled: meta.allows(target),
            ready: problem.is_none(),
            problem,
            note: note(&index.kind, target),
        });
    }
    targets.sort_by_key(|t| (!t.ready, !t.enabled, t.target != "web", t.target != HOST));
    let draft_changed = active.changed(&lib)?;
    let title = match index.kind.as_str() {
        "gallery" => meta.name.clone(),
        "battle" => battle::applied(&lib).ok().flatten().map_or(active.plan.title, |r| r.title),
        _ => active.plan.title,
    };
    ensure!(files == transfer::project_sources(&lib, false)?, changed());
    lib.verify_opened()?;
    Ok(Preflight {
        project_id: meta.project_id.clone(),
        version: meta.version.clone(),
        name: meta.name.clone(),
        engine_version: env!("CARGO_PKG_VERSION"),
        dimension: meta.dimension.clone(),
        title,
        kind: index.kind,
        source_hash: hash,
        revision,
        file_count: files.len(),
        bytes: index.total_bytes,
        draft_changed,
        issues: index.issues,
        targets,
        files,
    })
}
