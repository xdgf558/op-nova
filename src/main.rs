#![cfg_attr(windows, windows_subsystem = "windows")]
#[macro_use]
mod i18n;
mod acp;
mod android;
mod api;
mod art;
mod audio;
mod backdrop;
mod battle;
mod blender;
mod center;
mod codex;
mod demo;
mod design;
mod desktop;
mod discovery;
mod dispatch;
mod dispatch_panel;
mod existing;
mod guidelines;
mod imported;
mod library;
mod motion;
mod native_export;
mod package;
mod platform;
mod play;
#[cfg(test)]
mod play_tests;
mod portable;
mod program;
mod project;
mod references;
mod review;
mod routing;
mod runtime;
mod samples;
mod space;
mod star_pack;
mod studio;
mod survival;
mod tools;
mod ui;
mod update;
mod workfile;
mod workspace;
use anyhow::Result;
use library::{Library, default_dir};

const STUDIO_NAME: &str = "Station Cat";

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|a| a == "--nova-install") {
        return update::helper(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "--nova-version" || a == "--version") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--check-update") {
        println!("{}", update::latest()?.version);
        return Ok(());
    }
    if let Some(dir) = star_pack::game_resources(&std::env::current_exe()?) {
        i18n::init();
        return desktop::standalone(Library::at(dir), args.iter().any(|v| v == "--smoke-test"));
    }
    let mut root = default_dir();
    let explicit = args.first().is_some_and(|a| a == "--project");
    if explicit {
        anyhow::ensure!(args.len() > 1, "缺少项目路径");
        root = args[1].clone().into();
        args.drain(..2);
    }
    let command = args.first().map(String::as_str).unwrap_or("gui");
    if matches!(
        command,
        "gui" | "play" | "capture" | "review" | "survival" | "survival-frames" | "demo-frames"
    ) {
        i18n::init();
    }
    if matches!(command, "-h" | "--help" | "help") {
        let program = std::env::args_os().next().unwrap_or_default();
        let command = std::path::Path::new(&program).file_name().unwrap_or_default().to_string_lossy();
        println!(
            "{STUDIO_NAME} {}\nUsage: \"{command}\" [--project DIR] [gui | play | preview [map] | project '[JSON object]' | init | mcp | survival [--auto] | survival-export | demo [2D|3D|station] | COMMAND '[JSON object]']\n{}",
            env!("CARGO_PKG_VERSION"),
            serde_json::to_string_pretty(&api::schema())?
        );
        return Ok(());
    }
    if command == "project" {
        anyhow::ensure!(args.len() <= 2, "Usage: project '[JSON object]'");
        let params = serde_json::from_str(args.get(1).map(String::as_str).unwrap_or("{}"))?;
        println!("{}", workfile::command(&root, &params)?);
        return Ok(());
    }
    if command == "demo" {
        let sample = if args.get(1).is_some_and(|s| s == "station") {
            demo::station(&root)?
        } else {
            demo::create(&root, args.iter().any(|s| s == "2D"))?
        };
        println!("{}", serde_json::json!({"project":sample.0}));
        return Ok(());
    }
    if command == "gui" && !explicit {
        return desktop::landing(args.iter().any(|a| a == "--smoke-test"));
    }
    let lib = if command == "gui" {
        existing::editor(&root, root == default_dir())?
    } else {
        Library::open(&root, root == default_dir() || command == "init")?
    };
    match command {
        "acp-enable" | "acp-disable" => {
            println!(
                "{}",
                acp::configure(
                    args.get(1).ok_or_else(|| anyhow::anyhow!("需要 ACP 名称"))?,
                    command == "acp-enable"
                )?
            );
            Ok(())
        }
        "mcp" => api::serve(&lib),
        "preview" => {
            let map = args.get(1).is_some_and(|s| s == "map");
            anyhow::ensure!(args.len() == 1 || (map && args.len() == 2), "Usage: preview [map]");
            let path = portable::preview(&lib, map)?;
            println!("{}", serde_json::json!({"path":path}));
            Ok(())
        }
        "play" => desktop::play(lib, args.iter().any(|a| a == "--smoke-test")),
        "gui" => desktop::run(lib, args.iter().any(|a| a == "--smoke-test")),
        "survival-frames" => survival::frames(lib),
        "survival-export" => {
            let cfg = survival::Config::load(&lib)?;
            println!(
                "{}",
                serde_json::json!({"path":star_pack::pack(&lib,&cfg)?,"target":std::env::consts::OS})
            );
            Ok(())
        }
        "survival" => desktop::launch(
            lib,
            args.iter().any(|a| a == "--smoke-test"),
            Some(args.iter().any(|v| v == "--auto")),
        ),
        "demo-frames" => demo::frames(lib),
        "capture" => desktop::capture(
            lib,
            args.get(1).map(String::as_str).unwrap_or("nova.png"),
            args.iter().any(|v| v == "small"),
            args.iter().find_map(|v| v.parse::<usize>().ok()),
        ),
        name => {
            let params = serde_json::from_str(args.get(1).map(|v| v.as_str()).unwrap_or("{}"))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&api::call(
                    &lib,
                    if name == "init" { "assets" } else { name },
                    &params
                )?)?
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod checks;
