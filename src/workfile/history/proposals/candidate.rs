use super::*;
use crate::project;

fn as_file<T: Serialize>(output: &mut Output, key: &str, v: &T, limit: usize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(v)?;
    ensure!(bytes.len() < limit, "Too large: {key}");
    output.insert(key.into(), bytes);
    Ok(())
}

fn encounter(h: &History, a: &mut Active, mut rules: battle::Rules, output: &mut Output) -> Result<()> {
    if a.entry.game.is_some() && manifest(&h.lib)?.is_some_and(|m| m.dimension == a.meta.dimension) {
        project::fill_art(&h.lib, &mut rules)?;
    }
    rules.validate(&h.lib)?;
    ensure!(
        !rules.compile()?.path.is_empty(),
        tr("战斗无法通关，请先调整数值", "No winning path. Adjust the battle first.")
    );
    for file in [battle::DRAFT, battle::LIVE] {
        a.entry.superseded.remove(file);
        as_file(output, file, &rules, 100000)?;
    }
    Ok(())
}

pub(super) struct Candidate {
    pub output: Output,
    pub script: Option<(crate::program::Program, String)>,
}
pub(super) fn build(h: &History, files: &Files, payload: Payload) -> Result<Candidate> {
    let lib = &h.lib;
    let mut active = active(lib)?.context("Missing active game")?;
    let mut output = Output::new();
    let mut script = None;
    let original = serde_json::to_value(&active.entry)?;
    let mut meta = active.meta.clone();
    match payload {
        Payload::Balance { edits } => {
            ensure!(matches!(active.plan.game, Some(Game::Script { .. })), "Expected a script game");
            return Ok(Candidate { output: balance::build(h, files, &edits)?, script });
        }
        Payload::Battle { before, rules } => {
            ensure!(
                matches!(active.plan.game, Some(Game::Battle { .. }) | None) && meta.runtime != "survival",
                tr("请在战斗或空白工程中使用战斗提案", "Use a battle or blank project for battle rules.")
            );
            // Old proposals serialized a localized starter even when no
            // authored battle existed. New ones record the absence explicitly.
            let authored = project::authored(lib)?;
            let matches = match (authored.as_ref(), before.as_deref()) {
                (None, Some(old)) => [false, true].into_iter().any(|en| *old == battle::Rules::starter(en)),
                (current, baseline) => current == baseline,
            };
            ensure!(matches, stale());
            if !meta.modules.iter().any(|m| m == "battle") {
                meta.modules.push("battle".into());
            }
            encounter(h, &mut active, *rules, &mut output)?;
        }
        Payload::Draft => {
            ensure!(
                meta.runtime != "survival" && !present(&lib.0.join("web.json"))? && meta.runtime != "web",
                tr(
                    "自定义网页与生存模板请保留原入口，在空白工程中采用新玩法",
                    "For custom Web and Survival, use a blank project for a new game."
                )
            );
            let doc = project::document(lib)?.context(stale())?;
            let draft: Plan = serde_json::from_value(doc["plan"].clone())?;
            draft.validate()?;
            ensure!(crate::play::valid(&draft.title, 120), "Invalid game title");
            let game = draft.game.as_ref().context("Missing playable draft")?;
            let dimension = doc["dimension"].as_str().unwrap_or("3D");
            ensure!(matches!(dimension, "2D" | "3D") && dimension == design::draft_dimension(lib), stale());
            if let Game::Script { program } = game {
                program.check()?;
                script = Some((program.clone(), dimension.to_owned()));
            } else {
                game.validate(lib)?;
            }
            let mut entry = serde_json::to_value(game)?;
            if let Game::Script { program } = game {
                entry.as_object_mut().context("Expected script game")?.remove("code");
                entry["script"] = json!(SCRIPT);
                output.insert(SCRIPT.into(), program.code.as_bytes().to_vec());
            }
            if meta.dimension != dimension {
                active.entry.art.clear();
            }
            meta.dimension = dimension.to_owned();
            active.meta.dimension = meta.dimension.clone();
            active.entry.brief_hash = brief_hash(lib)?;
            active.entry.plan_hash = Some(plan_hash(&draft)?);
            active.entry.title = draft.title;
            active.entry.pitch = draft.pitch;
            active.entry.game = Some(entry);
            meta.modules
                .retain(|m| !matches!(m.as_str(), "battle" | "story" | "world" | "script" | "gallery"));
            meta.modules.push(kind(Some(game)).to_owned());
            if let Game::Battle { rules } = game {
                encounter(h, &mut active, *rules.clone(), &mut output)?;
            } else {
                for file in [battle::DRAFT, battle::LIVE] {
                    if let Some(hash) = files.get(file) {
                        active.entry.superseded.insert(file.into(), hash.clone());
                    }
                }
            }
        }
    }
    if serde_json::to_value(&active.entry)? != original {
        as_file(&mut output, ENTRY, &active.entry, 2 * 1024 * 1024)?;
    }
    meta.validate()?;
    if manifest(lib)?.as_ref() != Some(&meta) {
        as_file(&mut output, FILE, &meta, 65536)?;
    }
    Ok(Candidate { output, script })
}

fn walk(
    file: &str,
    key: String,
    from: Option<&Value>,
    to: Option<&Value>,
    fields: &mut Vec<Field>,
) -> Result<()> {
    if from == to {
        return Ok(());
    }
    ensure!(fields.len() < 4096, "Too many individual changes for one review");
    match (from, to) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            for name in a.keys().chain(b.keys()).collect::<std::collections::BTreeSet<_>>() {
                let escaped = name.replace('~', "~0").replace('/', "~1");
                walk(file, format!("{key}/{escaped}"), a.get(name), b.get(name), fields)?;
            }
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            for i in 0..a.len().max(b.len()) {
                walk(file, format!("{key}/{i}"), a.get(i), b.get(i), fields)?;
            }
        }
        _ => fields.push(Field {
            file: file.into(),
            pointer: key,
            subject: None,
            before: from.cloned(),
            after: to.cloned(),
        }),
    }
    Ok(())
}

pub(super) fn describe(
    file: &str,
    before: Option<&[u8]>,
    after: &[u8],
    fields: &mut Vec<Field>,
) -> Result<()> {
    let decode = |bytes: &[u8]| -> Result<Value> {
        if file == SCRIPT {
            Ok(Value::String(std::str::from_utf8(bytes)?.to_owned()))
        } else {
            Ok(serde_json::from_slice(bytes)?)
        }
    };
    let old = before.map(decode).transpose()?;
    let new = decode(after)?;
    let start = fields.len();
    walk(file, String::new(), old.as_ref(), Some(&new), fields)?;
    if file.starts_with("content/") {
        for field in &mut fields[start..] {
            if let Some((parent, _)) = field.pointer.rsplit_once('/') {
                field.subject = new.pointer(parent).and_then(|row| row["id"].as_str()).map(|id| {
                    if let Some((reward, _)) = parent.rsplit_once("/items/")
                        && let Some(label) = new.pointer(reward).and_then(|row| row["id"].as_str())
                    {
                        return format!("{label} / {id}");
                    }
                    id.to_owned()
                });
            }
        }
    }
    if fields.len() == start {
        fields.push(Field {
            file: file.into(),
            pointer: String::new(),
            subject: None,
            before: before.map(|b| json!(digest(b))),
            after: Some(json!(digest(after))),
        });
    }
    Ok(())
}
