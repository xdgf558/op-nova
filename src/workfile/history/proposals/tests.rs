use super::super::tests::project;
use super::*;

const MAP: &str = "content/bunker.json";
fn tuning() -> Value {
    json!([
        {"file":MAP,"pointer":"/enemies/0/hp","before":70,"after":100},
        {"file":MAP,"pointer":"/rewards/1/items/0/qty","before":4,"after":6}
    ])
}

#[test]
fn tuning_only_replaces_selected_numbers_and_is_undoable() -> Result<()> {
    let (_tmp, lib) = project()?;
    let f = lib.0.join(MAP);
    let old = fs::read_to_string(&f)?.replace("\r\n", "\n").replace('\n', "\r\n");
    fs::write(&f, &old)?;
    let originals = transfer::project_sources(&lib, false)?;
    let id = propose_balance(&lib, "潜伏者", &tuning())?.id;
    let cmp = review(&lib, &id)?;
    assert_eq!(cmp.fields.len(), 2);
    assert_eq!(cmp.files.len(), 1);
    assert_eq!(transfer::project_sources(&lib, false)?, originals);
    assert!(super::super::list(&lib)?.snapshots.is_empty());
    let result = accept(&lib, &id, &cmp.expected_revision)?;
    assert_eq!(result.changed, 1);
    assert_eq!(
        fs::read_to_string(&f)?,
        old.replacen("\"hp\":70", "\"hp\":100", 1).replacen("\"qty\":4", "\"qty\":6", 1)
    );
    assert!(list(&lib)?.items.is_empty());
    assert!(accept(&lib, &id, &cmp.expected_revision).is_err());
    assert!(reject(&lib, &id).is_err());
    let snapshots = super::super::list(&lib)?.snapshots;
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].cause, Cause::BeforeProposal);
    let key = result.safety_snapshot;
    let diff = diff(&lib, &key)?;
    restore(&lib, &key, &diff.current_revision)?;
    assert_eq!(transfer::project_sources(&lib, false)?, originals);
    assert!(list(&lib)?.items.is_empty());
    Ok(())
}
#[test]
fn reward_changes_name_the_parent_and_item() -> Result<()> {
    let old = br#"{"rewards":[{"id":"safe","items":[{"id":"scrap","qty":1}]},{"id":"boss","items":[{"id":"scrap","qty":1}]}]}"#;
    let new = std::str::from_utf8(old)?.replace(":1", ":2");
    let mut changes = vec![];
    candidate::describe(MAP, Some(old), new.as_bytes(), &mut changes)?;
    assert_eq!(changes[0].subject.as_deref(), Some("safe / scrap"));
    assert_eq!(changes[1].subject.as_deref(), Some("boss / scrap"));
    Ok(())
}

#[test]
fn stale_inputs_foreign_ids_and_locks_never_apply() -> Result<()> {
    let (_tmp, lib) = project()?;
    let file = lib.0.join(MAP);
    let bytes = fs::read(&file)?;
    let id = propose_balance(&lib, "x", &tuning())?.id;
    let v = review(&lib, &id)?.expected_revision;
    assert!(review(&lib, "../game.md").is_err());
    assert!(command(&lib, &json!({"op":"reject","id":id,"projectId":"wrong"})).is_err());
    let lock = lib.lock()?;
    assert!(reject(&lib, &id).is_err());
    assert!(accept(&lib, &id, &v).is_err());
    drop(lock);
    fs::write(lib.0.join("other.png"), b"new")?;
    assert!(accept(&lib, &id, &v).is_err());
    assert_ne!(v, review(&lib, &id)?.expected_revision);
    fs::write(&file, [bytes.as_slice(), b" "].concat())?;
    assert!(review(&lib, &id).is_err());
    assert!(accept(&lib, &id, &v).is_err());
    reject(&lib, &id)?;
    assert!(list(&lib)?.items.is_empty());
    assert_eq!(fs::read(&file)?, [bytes.as_slice(), b" "].concat());
    assert!(super::super::list(&lib)?.snapshots.is_empty());
    Ok(())
}
#[test]
fn only_declared_valid_existing_fields_can_be_proposed() -> Result<()> {
    let (_tmp, lib) = project()?;
    fs::copy(lib.0.join(MAP), lib.0.join("content/extra.json"))?;
    let original = transfer::project_sources(&lib, false)?;
    for (field, bad) in [
        ("before", json!(75)),
        ("after", json!(-1)),
        ("after", json!("text")),
        ("pointer", json!("/maps/0/points/2/x")),
        ("pointer", json!("/enemies/00/hp")),
        ("file", json!("content/extra.json")),
        ("file", json!("content/../nova.json")),
        ("script", json!("run")),
    ] {
        let mut edits = tuning();
        edits[0][field] = bad;
        assert!(propose_balance(&lib, "test", &edits).is_err(), "{edits}");
    }
    let repeat = &tuning()[0];
    assert!(propose_balance(&lib, "test", &json!([repeat, repeat])).is_err());
    assert!(list(&lib)?.items.is_empty());
    assert_eq!(transfer::project_sources(&lib, false)?, original);
    Ok(())
}
#[test]
fn tampering_is_isolated_from_other_proposals_and_snapshots() -> Result<()> {
    let (_tmp, lib) = project()?;
    let id = propose_balance(&lib, "T1", &tuning())?.id;
    let cmp = review(&lib, &id)?;
    let path = lib.0.join(".forge/proposals").join(format!("{id}.json"));
    let mut doc: Value = serde_json::from_slice(&fs::read(&path)?)?;
    doc["edits"][0]["after"] = json!(200);
    fs::write(path, serde_json::to_vec(&doc)?)?;
    assert!(accept(&lib, &id, &cmp.expected_revision).is_err());
    let other = propose_balance(&lib, "T2", &tuning())?.id;
    let queue = list(&lib)?;
    assert_eq!(queue.unreadable, 1);
    assert_eq!(queue.items.len(), 1);
    reject(&lib, &other)?;
    assert!(review(&lib, &other).is_err());
    Ok(())
}
fn new_project(kind: &str) -> Result<(super::super::tests::Fixture, Library)> {
    let (dir, _) = project()?;
    let path = dir.0.join("other");
    manage::create(&path, kind, None)?;
    Ok((dir, Library::open(&path, false)?))
}

#[test]
fn blank_battle_baseline_is_independent_of_editor_language() -> Result<()> {
    for legacy in [true, false] {
        let (_tmp, lib) = new_project("blank")?;
        let active = active(&lib)?.unwrap();
        let before = battle::Rules::starter(!crate::i18n::english());
        let mut new = before.clone();
        new.hp += 2;
        assert!(crate::project::authored(&lib)?.is_none());
        assert_ne!(battle::current(&lib)?, before);
        if legacy {
            let dir = lib.0.join(".forge/proposals");
            fs::create_dir_all(&dir)?;
            fs::write(
                dir.join(format!("{}-battle.json", library::stamp())),
                serde_json::to_vec(
                    &json!({"projectId":active.meta.project_id,"kind":"battle","briefHash":brief_hash(&lib)?,"before":before,"rules":new}),
                )?,
            )?;
        } else {
            let current = battle::current(&lib)?;
            let path = active.propose_battle(&lib, &design::brief(&lib)?, Some(&current), &new)?;
            let record: Value = serde_json::from_slice(&fs::read(path)?)?;
            assert_eq!(record.get("before"), Some(&Value::Null));
        }
        let id = list(&lib)?.items[0].id.clone();
        let cmp = review(&lib, &id)?;
        accept(&lib, &id, &cmp.expected_revision)?;
        assert_eq!(battle::applied(&lib)?, Some(new));
    }
    Ok(())
}

#[test]
fn old_and_new_battle_proposals_require_a_winning_path() -> Result<()> {
    for legacy in [true, false] {
        let (_tmp, lib) = new_project("2D")?;
        let a = active(&lib)?.unwrap();
        let before = battle::current(&lib)?;
        let mut new = before.clone();
        new.hp += 4;
        let dir = lib.0.join(".forge/proposals");
        if legacy {
            fs::create_dir_all(&dir)?;
            fs::write(
                dir.join(format!("{}-battle.json", library::stamp())),
                serde_json::to_vec(
                    &json!({"projectId":a.meta.project_id,"kind":"battle","briefHash":brief_hash(&lib)?,"before":before,"rules":new}),
                )?,
            )?;
        } else {
            a.propose_battle(&lib, &design::brief(&lib)?, Some(&before), &new)?;
        }
        let id = list(&lib)?.items[0].id.clone();
        let cmp = review(&lib, &id)?;
        assert_eq!(battle::current(&lib)?, before);
        accept(&lib, &id, &cmp.expected_revision)?;
        assert_eq!(battle::current(&lib)?, new);
        assert_eq!(battle::applied(&lib)?.unwrap(), new);
        let mut invalid = new.clone();
        invalid.turns = 1;
        invalid.waves[0].hp = 999;
        a.propose_battle(&lib, &design::brief(&lib)?, Some(&new), &invalid)?;
        let id = list(&lib)?.items[0].id.clone();
        assert!(review(&lib, &id).is_err());
        reject(&lib, &id)?;
    }
    Ok(())
}

fn script_plan() -> Plan {
    Plan {
        title: "Fresh start".into(),
        pitch: "Ship control".into(),
        game: Some(Game::Script {
            program: crate::program::Program {
                portrait: false,
                goal: "Reach the star".into(),
                controls: "Move".into(),
                systems: vec!["ship".into()],
                code: "function frame(dt,i,g){g.circle(10,10,4,'#bbbbbb')}".into(),
            },
        }),
        tasks: vec![design::Task {
            kind: "image".into(),
            name: "Ship".into(),
            brief: "Ship".into(),
            role: "hero".into(),
        }],
    }
}
#[test]
fn adopting_a_playable_draft_changes_the_entry_and_can_be_undone() -> Result<()> {
    let (_tmp, lib) = new_project("blank")?;
    let draft = script_plan();
    design::publish(&lib, "", &draft)?;
    let id = propose_draft(&lib, Some(&draft))?.id;
    let cmp = review(&lib, &id)?;
    assert!(cmp.files.iter().any(|c| c.path == SCRIPT));
    assert!(active(&lib)?.unwrap().plan.game.is_none());
    let result = accept(&lib, &id, &cmp.expected_revision)?;
    let next = active(&lib)?.unwrap();
    assert_eq!(next.plan.game, draft.game);
    assert_eq!(next.meta.dimension, "2D");
    assert!(next.meta.modules.iter().any(|m| m == "script"));
    assert!(!next.changed(&lib)?);
    let key = result.safety_snapshot;
    restore(&lib, &key, &diff(&lib, &key)?.current_revision)?;
    assert!(active(&lib)?.unwrap().plan.game.is_none());
    assert!(!lib.0.join(SCRIPT).exists());
    assert_eq!(design::read_plan(&lib, ""), Some(draft));
    Ok(())
}

#[test]
fn browsing_never_executes_a_script_and_a_broken_draft_is_not_installed() -> Result<()> {
    let (_tmp, lib) = new_project("blank")?;
    let mut draft = script_plan();
    let Some(Game::Script { program }) = draft.game.as_mut() else { unreachable!() };
    program.code = "throw new Error('do not run this while reviewing')".into();
    fs::write(
        lib.0.join("plan.json"),
        serde_json::to_vec(&json!({"source":"","dimension":"2D","plan":draft}))?,
    )?;
    let id = propose_draft(&lib, Some(&draft))?.id;
    let cmp = review(&lib, &id)?;
    assert!(accept(&lib, &id, &cmp.expected_revision).is_err());
    assert!(active(&lib)?.unwrap().plan.game.is_none());
    assert!(!lib.0.join(SCRIPT).exists());
    assert!(super::super::list(&lib)?.snapshots.is_empty());
    reject(&lib, &id)?;
    Ok(())
}
#[cfg(unix)]
#[test]
fn linked_inbox_or_decision_dir_cannot_touch_foreign_files() -> Result<()> {
    use std::os::unix::fs::symlink;
    let (tmp, lib) = project()?;
    let external = tmp.0.join("foreign");
    fs::create_dir(&external)?;
    let folder = lib.0.join(".forge/proposals");
    symlink(&external, &folder)?;
    assert!(propose_balance(&lib, "T", &tuning()).is_err());
    assert!(list(&lib).is_err());
    fs::remove_file(folder)?;
    let id = propose_balance(&lib, "T", &tuning())?.id;
    let cmp = review(&lib, &id)?;
    let hist = history_dir(&lib);
    fs::create_dir(&hist)?;
    symlink(&external, hist.join("decisions"))?;
    assert!(accept(&lib, &id, &cmp.expected_revision).is_err());
    assert!(reject(&lib, &id).is_err());
    assert_eq!(fs::read_dir(external)?.count(), 0);
    Ok(())
}

#[test]
fn crash_before_decision_leaves_proposal_pending_after_recovery() -> Result<()> {
    let (_tmp, lib) = project()?;
    let id = propose_balance(&lib, "recover", &tuning())?.id;
    let h = History::open(&lib)?;
    let (review, files, candidate) = h.evaluate(&id)?;
    let (key, _) = h.stage_proposal(files.clone(), candidate.output)?;
    assert!(diff(&lib, &key).is_err());
    super::super::restore::interrupt_proposal(&h, &id, &key)?;
    assert_ne!(h.current()?, files);
    assert!(accept(&lib, &id, &review.expected_revision).is_err());
    let ticket = Recovery::load(&lib)?.unwrap();
    ticket.rollback()?;
    assert_eq!(h.current()?, files);
    assert_eq!(list(&lib)?.items.len(), 1);
    accept(&lib, &id, &review.expected_revision)?;
    assert_ne!(h.current()?, files);
    assert!(!history_dir(&lib).join(PENDING).exists());
    assert!(list(&lib)?.items.is_empty());
    Ok(())
}

#[test]
fn invalidated_script_proposal_cannot_reread_a_newer_draft() -> Result<()> {
    let (_tmp, lib) = new_project("blank")?;
    let mut draft = script_plan();
    design::publish(&lib, "", &draft)?;
    let id = propose_draft(&lib, Some(&draft))?.id;
    let first = review(&lib, &id)?;
    draft.title = "Changed".into();
    design::publish(&lib, "", &draft)?;
    assert!(review(&lib, &id).is_err());
    assert!(accept(&lib, &id, &first.expected_revision).is_err());
    assert!(!lib.0.join(SCRIPT).exists());
    assert!(active(&lib)?.unwrap().plan.game.is_none());
    reject(&lib, &id)?;
    Ok(())
}
