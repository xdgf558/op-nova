use crate::{
    dispatch::generate,
    library::{Library, change_part},
    routing::{self, NAMES as KINDS},
    tools::Settings,
};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

pub fn schema() -> Vec<Value> {
    let s = json!({"type":"string"});
    let k = json!({"type":"string","enum":KINDS});
    let mut generation_kinds = KINDS.to_vec();
    generation_kinds.extend(["music", "sfx"]);
    let defs = [
        (
            "schedule",
            "Preview routing, configure rules, inspect history or run selected zero-based plan indices",
            json!({"op":{"enum":["preview","configure","queue","batch","history"]},"kind":k,"rule":{"type":"object"},"disabled":{"type":"array","items":s},"retry":{"type":"boolean"},"workers":{"type":"integer","minimum":1,"maximum":routing::MAX_WORKERS},"indices":{"type":"array","items":{"type":"integer","minimum":0}},"reference_image":{"type":"boolean"}}),
            vec![],
        ),
        ("review", "Replay the current script and capture a local visual review report", json!({}), vec![]),
        ("acp", "List available and enabled local ACP clients", json!({}), vec![]),
        (
            "package",
            "Package the current desktop prototype, an applied battle or an asset gallery",
            json!({"target":{"type":"string","enum":crate::package::TARGETS},"name":s,"appid":s,"expectedRevision":s,"projectId":s}),
            vec!["target"],
        ),
        (
            "game",
            "Read a project, save its brief or generate a playable prototype and asset tasks",
            json!({"op":{"enum":["get","save","plan"]},"brief":s,"dimension":{"enum":["auto","2D","3D"]}}),
            vec![],
        ),
        (
            "battle",
            "Inspect, draft, simulate or apply combat scripts. Actions are one-based skill numbers.",
            json!({"op":{"enum":["get","draft","simulate","apply"]},"script":{"type":"object"},"actions":{"type":"array","items":{"type":"integer"}}}),
            vec![],
        ),
        ("assets", "List project assets", json!({}), vec![]),
        (
            "providers",
            "List configured tools and selected models",
            json!({"refresh":{"type":"boolean"}}),
            vec![],
        ),
        (
            "select",
            "Select a provider and optional model for a task",
            json!({"kind":k,"provider":s,"model":s}),
            vec!["kind", "provider"],
        ),
        ("inspect", "Read an OP Studio model and named parts", json!({"file":s}), vec!["file"]),
        (
            "import",
            "Import a local PNG, JPEG, WebP, OP 3D, GLB or embedded glTF asset, including a Tripo result path",
            json!({"path":s,"name":s}),
            vec!["path"],
        ),
        (
            "create",
            "Create an editable OP model from a parts array",
            json!({"name":s,"parts":{"type":"array","items":{"type":"object"}}}),
            vec!["name", "parts"],
        ),
        (
            "patch",
            "Change one named part with an optional expected revision",
            json!({"file":s,"part":s,"patch":{"type":"object"},"revision":{"type":"string"}}),
            vec!["file", "part", "patch"],
        ),
        (
            "generate",
            "Create text, images or models. Explicit music or sfx jobs open Google Flow in Chrome and import one download. Google credits may apply.",
            json!({"kind":{"type":"string","enum":generation_kinds},"prompt":s,"source":s}),
            vec!["kind", "prompt"],
        ),
        ("export", "Export a GLB or copy an image to Exports", json!({"file":s}), vec!["file"]),
    ];
    defs.into_iter().map(|(name,desc,props,req)|json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"required":req,"additionalProperties":false}})).collect()
}
pub fn call(lib: &Library, name: &str, args: &Value) -> Result<Value> {
    lib.verify_opened()?;
    let s = |key: &str| args[key].as_str().with_context(|| format!("需要字符串 {key}"));
    let kind = || routing::kind(s("kind")?);
    let mut settings = Settings::load()?;
    Ok(match name {
        "schedule" => crate::dispatch::api(lib, settings, args)?,
        "package" if args.get("expectedRevision").is_some() || args.get("projectId").is_some() => {
            let optional = |key: &str| args.get(key).map(|_| s(key)).transpose();
            crate::workfile::build_center::export(
                lib,
                s("target")?,
                crate::workfile::build_center::Options {
                    name: optional("name")?,
                    appid: optional("appid")?,
                    expected_revision: optional("expectedRevision")?,
                    project_id: optional("projectId")?,
                    ..Default::default()
                },
            )?
        }
        "package" => crate::package::build_with_appid(
            lib,
            s("target")?,
            args["name"].as_str(),
            args["appid"].as_str(),
        )?,
        "review" => crate::review::review(lib)?,
        "battle" => crate::battle::api(lib, args)?,
        "game" => {
            let mut doc = crate::design::Design::load(lib)?;
            match args["op"].as_str().unwrap_or("get") {
                "save" => {
                    if let Some(value) = args["dimension"].as_str() {
                        crate::design::change_dimension(lib, value)?;
                    }
                    doc.replace(lib, s("brief")?.into(), false)?;
                    json!({"brief":doc.text})
                }
                "plan" => generate(lib, &settings, 4, &doc.text, None)?,
                "get" => {
                    let mut data =
                        json!({"brief":doc.text,"plan":doc.plan,"dimension":crate::design::dimension(lib)});
                    if let Some(active) = &doc.active {
                        data["active"] = json!(active.effective_game(lib)?);
                        data["draftChanged"] = json!(active.changed(lib)?);
                        data["projectId"] = json!(active.meta.project_id);
                    }
                    data
                }
                _ => bail!("未知游戏设计操作"),
            }
        }
        "assets" => {
            let mut list = json!({"project":lib.0,"assets":lib.list()?});
            match crate::audio::Bank::discover(lib) {
                Ok(bank) => list["audio"] = json!(bank.files.into_keys().collect::<Vec<_>>()),
                Err(e) => list["audioError"] = json!(e.to_string()),
            }
            list
        }
        "acp" => json!({"available":crate::acp::scan(),"enabled":crate::acp::enabled()}),
        "providers" => {
            let mut errors = vec![];
            if args["refresh"] == true {
                for name in crate::discovery::NAMES.into_iter().chain(["Codex"]) {
                    if let Err(err) = crate::discovery::refresh(name) {
                        errors.push(format!("{name}: {err}"));
                    }
                }
            }
            let mut catalog = settings.catalog();
            catalog["errors"] = json!(errors);
            catalog
        }
        "select" => {
            settings.select(kind()?, s("provider")?, args["model"].as_str().unwrap_or(""))?;
            json!(settings)
        }
        "inspect" if crate::imported::external(s("file")?) => {
            let imported = crate::imported::load(&std::fs::read(lib.path(s("file")?)?)?)?;
            json!({"meshes":imported.names,"triangles":imported.triangles,"clips":imported.clips})
        }
        "inspect" => json!(lib.model(s("file")?)?),
        "import" => json!({"file":lib.import(std::path::Path::new(s("path")?),args["name"].as_str())?}),
        "create" => {
            let m = serde_json::from_value(json!({"parts":args["parts"],"softbox":true}))?;
            json!({"file":lib.add_model(s("name")?,&m)?})
        }
        "patch" => {
            let file = s("file")?;
            let old = lib.model(file)?;
            if let Some(rev) = args["revision"].as_str() {
                anyhow::ensure!(
                    lib.list()?.iter().any(|e| e.file == file && e.revision == rev),
                    "素材版本已变化"
                )
            }
            let mut m = old.clone();
            change_part(&mut m, s("part")?, &args["patch"])?;
            lib.replace(file, &old, &m)?;
            json!({"file":file,"part":m.parts[m.active]})
        }
        "generate" if matches!(args["kind"].as_str(), Some("music" | "sfx")) => {
            use crate::audio::flow::{self, Kind};
            anyhow::ensure!(args.get("source").is_none(), "Choose any video directly in Flow");
            let kind = if args["kind"] == "music" { Kind::Music } else { Kind::Effect };
            flow::generate(lib, kind, s("prompt")?)?
        }
        "generate" => generate(lib, &settings, kind()?, s("prompt")?, args["source"].as_str())?,
        "export" => json!({"path":lib.export(s("file")?)?}),
        _ => bail!("未知命令 {name}"),
    })
}
fn handle(lib: &Library, msg: Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let p = &msg["params"];
    let output = match msg["method"].as_str()? {
        "initialize" => {
            const DEFAULT: &str = "2025-06-18";
            let version = p["protocolVersion"]
                .as_str()
                .filter(|v| ["2024-11-05", "2025-03-26", DEFAULT, "2025-11-25"].contains(v))
                .unwrap_or(DEFAULT);
            json!({
                "protocolVersion":version,
                "capabilities":{"tools":{}},
                "serverInfo":{"name":"op-nova","version":env!("CARGO_PKG_VERSION")}
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":schema()}),
        "tools/call" => match call(lib, p["name"].as_str().unwrap_or(""), &p["arguments"]) {
            Ok(v) => json!({"content":[{"type":"text","text":v.to_string()}],"structuredContent":v}),
            Err(e) => json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]}),
        },
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":output}))
}
pub fn serve(lib: &Library) -> Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let reply = match serde_json::from_str(&line?) {
            Ok(v) => handle(lib, v),
            Err(_) => {
                Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}))
            }
        };
        if let Some(value) = reply {
            writeln!(out, "{value}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[test]
fn mcp_initialize_negotiates_only_known_versions() {
    let lib = Library::at(std::env::temp_dir().join(crate::library::stamp()));
    let negotiated = |params: Value| {
        let request = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":params});
        handle(&lib, request).unwrap()["result"]["protocolVersion"].clone()
    };
    for version in ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"] {
        assert_eq!(negotiated(json!({"protocolVersion":version})), version);
    }
    for params in [json!({}), json!({"protocolVersion":1}), json!({"protocolVersion":"unknown"})] {
        assert_eq!(negotiated(params), "2025-06-18");
    }
}
