"""End-to-end scheduler checks. All workers are isolated local fixtures."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

if len(sys.argv)>1 and sys.argv[1]=="worker":
    data=json.load(sys.stdin)
    folder=Path(os.environ["OP_NOVA_HOME"])
    who=sys.argv[2]
    def mark(status):
        # Each process owns a separate journal. Windows append mode can lose
        # concurrent records written at the same offset in a shared file.
        with (folder/f"events-{os.getpid()}").open("a", encoding="utf-8") as sink:
            # macOS Python before 3.10 offsets monotonic() per process.
            # Compare workers on the OS clock, including failed attempts.
            now = time.clock_gettime_ns(time.CLOCK_MONOTONIC) if sys.platform == "darwin" else time.monotonic_ns()
            print(json.dumps([now,who,status,data["model"]]),file=sink,flush=True)
    mark("start")
    # In the first batch Pencil can start long after Art, following two
    # failed providers. Neither worker may finish until both have entered.
    pair = folder / "parallel-check"
    if pair.is_dir():
        for kind in ("model", "image", "battle"):
            marker = "RULE_" + kind.upper()
            for field in ("prompt", "brief"):
                assert (marker in data[field]) == (data["kind"] == kind)
                assert "RULE_ALWAYS" in data[field] and "RULE_AUDIO" not in data[field]
    if who in ("Pencil", "Art") and pair.is_dir():
        peer = "Art" if who == "Pencil" else "Pencil"
        (pair / who).touch(exist_ok=False)
        deadline = time.monotonic() + 8
        while not (pair / peer).is_file():
            if time.monotonic() >= deadline:
                mark("timeout")
                raise TimeoutError(f"{who} did not overlap with {peer}")
            time.sleep(.01)
        mark("paired")
    if who=="Malformed":
        print("not JSON")
        sys.exit(0)
    if who=="Busy":
        print('error')
        sys.exit(7)
    if who=="Changed":
        (folder/"project/game.md").write_text("外部新描述")
    if who in ("SwapPlan","SwapBattle"):
        (folder/"swap").rename(folder/"saved-original")
        (folder/"other").rename(folder/"swap")
    if who=="SwapBattle":
        result=json.loads((folder/"baseline.json").read_text())
        result["hp"]+=1
    elif who=="Tuner":
        assert data["kind"]=="text" and "Station Cat balance proposal" in data["brief"]
        assert "crawler" in data["brief"] and "/enemies/0/hp" in data["brief"]
        assert not any(word in data["brief"] for word in ["private-brief","web/demo", "actor.js", "content/", "camp", "bunker4"])
        assert not data["references"]
        result={"edits":[{"pointer":"/enemies/0/hp","before":70,"after":100},
                         {"pointer":"/rewards/1/items/0/qty","before":4,"after":6}]}
        if "wrong-file" in data["brief"]:
            result["edits"][0]["file"]="content/camp.json"
        if "changed-pack" in data["brief"]:
            with (folder/"station/content/bunker.json").open("ab") as f:
                f.write(b" ")
    elif who in ("Starter","SwapPlan"):
        game=dict(kind="script", goal="Move", controls="Click", systems=["Movement"],
                  code="function frame(dt,i,g){g.circle(22,22,9,'#ffffff')}")
        result=dict(title="Blue dot",pitch="Explore",game=game,
                    tasks=[dict(name="Pilot",kind="image",brief="Pilot",role="hero")])
    elif who=="Planner":
        assert "JSON" in data["brief"]
        tasks=[dict(name=n,kind=k,brief="制作"+n) for k,n in
               [("model","主角"),("image","背景"),("battle","技能"),("battle","首领")]]
        result=dict(title="fixture",pitch="守住车站",tasks=tasks)
    elif data["kind"]=="model":
        result=dict(name="小飞船",parts=[dict(id="ship",kind="sphere")])
    elif data["kind"]=="image":
        dest=Path(data["output_dir"])/"image.png"
        shutil.copyfile(Path(__file__).resolve().parents[1]/"assets/nova-mark-64.png",dest)
        result=dict(file="image.png")
    elif data["kind"]=="battle":
        assert "小飞船.op" in data["brief"] and "首领" in data["brief"] and "技能" in data["brief"]
        result=json.loads((folder/"rules.json").read_text())
        result["model"]="小飞船.op"
    else:
        result=dict(text="润色完成")
    mark("end")
    print(json.dumps(result))
    sys.exit(0)
binary=Path(sys.argv[1] if len(sys.argv)>1 else "target/release/op-nova").resolve()


def check_planning(root):
    """Use the same game/plan path as the editor, without using real model accounts."""
    home = root / "Harness/node/bin"
    home.mkdir(parents=True)
    project = root / "project"
    log = root / "calls"
    cache = root / "Codex.login"
    env = dict(os.environ, OP_NOVA_HOME=str(root), HOME=str(root), CODEX_HOME=str(root/"cli"))
    # Shadow every built-in, including fallback tools installed on the host.
    for name in ("codex", "agy", "claude", "opencode", "grok", "dsh"):
        exe = home / name
        exe.write_text(r'''#!/bin/sh
set -eu
tool=${0##*/}
echo "$tool $1" >> "$OP_NOVA_HOME/calls"
case "$tool $1" in
  'codex login')
    if [ "$CASE" = max ]; then
      echo 'Error loading configuration: unknown variant `max`, expected one of `high`, `xhigh`' >&2
      exit 1
    fi
    if [ "$CASE" = logout ]; then echo 'Not logged in' >&2; exit 1; fi
    if [ "$CASE" = error ]; then echo 'Unrelated CLI error' >&2; exit 1; fi
    echo 'Logged in' >&2; exit 0 ;;
  'codex -c')
    test "$CASE" = max && test "$2" = 'model_reasoning_effort="high"' && test "$3 $4" = 'login status' || exit 2
    echo 'Logged in' >&2; exit 0 ;;
  'codex exec')
    cat > "$OP_NOVA_HOME/plan-input"
    if [ "$CASE" = rejected ]; then echo 'ERROR: {"code":"model_not_found","message":"private prompt"}' >&2; exit 1; fi
    if [ "$CASE" = fail ]; then exit 1; fi
    printf '%s\n' "$@" > "$OP_NOVA_HOME/exec-args" ;;
  'agy --mode') test "$2" = plan
    for arg do last="$arg"; done
    printf '%s' "$last" > "$OP_NOVA_HOME/plan-input"
    if [ "$CASE" = rejected ]; then echo 'command permission was auto-denied' >&2; exit 0; fi ;;
  *) exit 2 ;;
esac
echo '{"title":"Test","pitch":"Play","tasks":[{"name":"Sky","kind":"image","brief":"Sunset"}]}'
''', encoding="utf-8")
        exe.chmod(0o755)

    def call(command, case="normal", **args):
        log.write_text("")
        result = subprocess.run([binary, "--project", project, command, json.dumps(args)],
                                env=dict(env, CASE=case), text=True, capture_output=True, timeout=15)
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    rules = root / "design-requirements.json"
    texts = ["建模\n" + "甲" * 9996 + "一", "界面\n" + "乙" * 9996 + "二", "战斗数值与伤害"]
    entries = [dict(text=text, enabled=True) for text in texts]
    entries.insert(1, dict(text="OFF_RULE", enabled=False, always=True))
    entries.append(dict(text="音效设计 AUDIO_ONLY", enabled=True))
    rules.write_text(json.dumps(entries, ensure_ascii=False), encoding="utf-8")

    def verify_rules():
        sent = (root / "plan-input").read_text(encoding="utf-8")
        expected = json.dumps(texts, ensure_ascii=False, separators=(",", ":"))
        assert sent.count(expected) == 1 and sent.index(expected) < sent.index("Test brief")
        assert "OFF_RULE" not in sent and "AUDIO_ONLY" not in sent

    call("game", op="save", brief="Test brief · 做一款 3D 战斗游戏，支持 UI 界面")
    cache.write_text("no")
    assert call("game", "max", op="plan")["provider"] == "Codex"
    verify_rules()
    (root / "plan-input").unlink()
    assert log.read_text().splitlines() == ["codex login", "codex -c", "codex exec"]
    assert cache.read_bytes() == b"yes"
    assert not any("reasoning_effort" in arg for arg in (root / "exec-args").read_text().splitlines())
    preview = call("schedule")
    assert not log.read_text()
    assert [t["provider"] for t in preview["routes"]["plan"]["candidates"][:2]] == ["Codex", "Antigravity"]
    assert next(d for d in preview["devices"] if d["name"] == "Codex")["status"] == "已登录"

    assert call("game", "logout", op="plan")["provider"] == "Antigravity"
    verify_rules()
    rules.unlink()
    assert cache.read_bytes() == b"no" and log.read_text().splitlines() == ["codex login", "agy --mode"]
    assert call("game", "error", op="plan")["provider"] == "Antigravity"
    assert cache.read_bytes() == b"no" and "codex -c" not in log.read_text()
    assert call("game", "fail", op="plan")["provider"] == "Antigravity"
    assert log.read_text().splitlines() == ["codex login", "codex exec", "agy --mode"]
    call("schedule", op="configure", disabled=["Codex"])
    assert call("game", op="plan")["provider"] == "Antigravity"
    assert log.read_text().splitlines() == ["agy --mode"]
    call("schedule", op="configure", disabled=[], retry=False, kind="plan",
         rule=dict(auto=True, priority=[dict(provider="Antigravity")]))
    assert call("game", op="plan")["provider"] == "Antigravity"
    assert log.read_text().splitlines() == ["agy --mode"]

    # Image references must skip the text-only tool even when explicitly preferred.
    refs = project / ".forge/references"
    (refs / "1").mkdir(parents=True)
    (refs / "list.json").write_text(json.dumps([dict(id="1", name="test", frames=1, video=False)]))
    shutil.copyfile(Path(__file__).resolve().parents[1]/"assets/nova-mark-64.png", refs/"1/0.jpg")
    assert call("game", op="plan")["provider"] == "Codex"
    assert "--image" in (root / "exec-args").read_text().splitlines()
    config = root / "cli"
    config.mkdir()
    settings = 'model = "current-model"\nmodel_reasoning_effort = "max"\n[profiles.test]\nmodel = "different"\n'
    (config/"config.toml").write_text(settings)
    (config/"models_cache.json").write_text(json.dumps(dict(models=[dict(slug="current-model",visibility="list")])))
    assert call("game", op="plan")["model"] == "current-model"
    args = (root/"exec-args").read_text().splitlines()
    assert args[args.index("--model")+1] == "current-model" and "--ignore-user-config" in args
    assert "max" not in args and (config/"config.toml").read_text() == settings
    shutil.rmtree(refs)
    call("schedule",op="configure",retry=True,kind="plan",
         rule=dict(auto=False,priority=[dict(provider="Codex"),dict(provider="Codex",model="current-model"),
                                        dict(provider="Antigravity")]))
    route=call("schedule")["routes"]["plan"]
    assert route["preferred"] == len(route["candidates"]) == 2
    assert call("game","fail",op="plan")["provider"] == "Antigravity"
    assert log.read_text().splitlines() == ["codex login", "codex exec", "agy --mode"]
    (config/"models_cache.json").write_text('{"models":[]}')
    assert call("game",op="plan")["model"] == ""
    assert "--model" not in (root/"exec-args").read_text().splitlines()
    call("schedule",op="configure",retry=True,kind="plan",
         rule=dict(auto=False,priority=[dict(provider="Codex",model="user-choice"),dict(provider="Antigravity")]))
    assert call("game",op="plan")["model"] == "user-choice"
    result = subprocess.run([binary,"--project",project,"game",'{"op":"plan"}'],
                            env=dict(env,CASE="rejected"),text=True,capture_output=True,timeout=15)
    assert result.returncode and "private prompt" not in result.stderr
    assert "不支持此模型" in result.stderr or "Model unavailable" in result.stderr, result.stderr
    assert "命令权限" in result.stderr or "command permission" in result.stderr, result.stderr
    print("OK: Codex status, cache recovery, Antigravity fallback, explicit rules and image references")


def check_blender(root):
    """Keep Codex offline. Set STATION_CAT_TEST_BLENDER to exercise a real Blender install."""
    provider = "Blender + Codex"
    project = root / "project"
    harness = root / "Harness/node/bin"
    harness.mkdir(parents=True)
    codex = harness / "codex"
    codex.write_text(r'''#!/bin/sh
set -eu
if [ "$1" = login ]; then
    if [ -f "$OP_NOVA_HOME/logout" ]; then echo 'Not logged in' >&2; exit 1; fi
    if [ -n "${SWAP_PATH:-}" ]; then cp "$SWAP_DATA" "$SWAP_PATH"; fi
    echo 'Logged in' >&2; exit 0
fi
test "$1" = exec
printf '%s\n' "$@" > "$OP_NOVA_HOME/args"
cat > "$OP_NOVA_HOME/prompt"
cat "$OP_NOVA_HOME/reply"
''')
    codex.chmod(0o755)
    stub = root / "local blender"
    stub.write_text(r'''#!/bin/sh
set -eu
test "$*" = '--background --factory-startup --offline-mode --disable-autoexec --threads 2 --python-exit-code 1 --python build.py'
test -s parts.json && test -s build.py
echo BLENDER > model.blend
if [ -f "$OP_NOVA_HOME/invalid" ]; then
    echo invalid > model.glb
else
    cp "$OP_NOVA_HOME/sample.glb" model.glb
fi
''')
    stub.chmod(0o755)
    env = dict(os.environ, OP_NOVA_HOME=str(root), HOME=str(root), STATION_CAT_BLENDER=str(stub))

    def call(command, fail=False, **args):
        p = subprocess.run([binary, "--project", project, command, json.dumps(args)],
                           capture_output=True, text=True, env=env, timeout=90)
        assert (p.returncode != 0) == fail, (p.stderr, p.stdout)
        if not fail:
            return json.loads(p.stdout)

    def generate(fail=False, **args):
        return call("generate", fail, kind="model", prompt="Lunar probe", **args)

    rules = dict(auto=False, priority=[dict(provider=provider, model="fixture-model")])
    assert provider not in json.dumps(call("schedule")["routes"]["model"])
    call("schedule", True, op="configure", kind="image", rule=rules)
    call("schedule", op="configure", kind="model", rule=rules)
    call("game", op="save", brief="private-game-description", dimension="3D")
    for disabled in (["Codex"], [provider]):
        call("schedule", op="configure", disabled=disabled)
        assert not call("schedule")["routes"]["model"]["candidates"]
        generate(True)
    call("schedule", op="configure", disabled=[])
    env["STATION_CAT_BLENDER"] = str(root / "missing")
    generate(True)
    env["STATION_CAT_BLENDER"] = str(stub)
    (root / "logout").touch()
    generate(True)
    assert not (root / "args").exists()
    (root / "logout").unlink()

    reply = root / "reply"
    parts = [dict(id=k, kind=k, color="#d4fa42", metallic=.4, roughness=.7, emission=.1,
                  at=[i * 30, 5, -10], size=[20, 35, 25], rotate=[15, 30, 45])
             for i, k in enumerate(("box", "sphere", "cone", "cylinder", "torus", "capsule"))]
    reply.write_text(json.dumps(dict(name="Probe", parts=parts, file="/bad/path")))
    generate(True)
    assert not list((root / "Runs").glob("*/Blender"))
    reply.write_text(json.dumps(dict(name="Probe", parts=parts)))
    (root / "invalid").touch()
    generate(True)
    assert not list(project.glob("Probe*.glb"))
    (root / "invalid").unlink()
    native = call("create", name="Sample", parts=parts)["file"]
    real = os.getenv("STATION_CAT_TEST_BLENDER")
    if real:
        env["STATION_CAT_BLENDER"] = real
    else:
        shutil.copyfile(call("export", file=native)["path"], root / "sample.glb")
    ref = Path(__file__).resolve().parents[1] / "assets/nova-mark-64.png"
    source = call("import", path=str(ref))["file"]
    # A different, valid asset can replace the selected file while sign-in is being checked.
    other = call("create", name="Second", parts=parts[:1])["file"]
    call("schedule", op="configure", kind="image", rule=dict(auto=False, priority=[dict(provider="Codex")]))
    (root / "args").unlink()
    for kind, asset, replacement in (("model", native, project / other),
                                     ("model", source, ref.with_name("nova.png")),
                                     ("image", source, ref.with_name("nova.png"))):
        selected = project / asset
        before = selected.read_bytes()
        env.update(SWAP_PATH=str(selected), SWAP_DATA=str(replacement))
        call("generate", True, kind=kind, prompt="Keep the chosen asset", source=asset)
        assert selected.read_bytes() == replacement.read_bytes() != before
        assert not (root / "args").exists(), "reference changed but Codex received a request"
        selected.write_bytes(before)
    del env["SWAP_PATH"], env["SWAP_DATA"]
    # A generic asset prompt is enough. Route by the model task, not project boilerplate.
    design_rules = root / "design-requirements.json"
    mesh = "3D 建模要求\n".ljust(9998, "甲") + "尾标"
    design_rules.write_text(json.dumps([
        dict(text=mesh, enabled=True),
        dict(text="UI 界面\n".ljust(10000, "乙"), enabled=True),
        dict(text="战斗数值 BATTLE_ONLY", enabled=True),
        dict(text="材质要求 OFF_RULE", enabled=False, always=True)
    ], ensure_ascii=False), encoding="utf-8")
    result = generate(source=source)
    design_rules.unlink()
    args = (root / "args").read_text().splitlines()
    assert args[args.index("--sandbox") + 1] == "read-only" and "--ignore-user-config" in args
    assert args[args.index("--model") + 1] == "fixture-model"
    assert Path(args[args.index("--image") + 1]).read_bytes() == ref.read_bytes()
    prompt = (root / "prompt").read_text()
    assert "Lunar probe" in prompt and "private-game-description" not in prompt
    assert prompt.count(json.dumps([mesh], ensure_ascii=False)) == 1
    assert all(tag not in prompt for tag in ("乙", "BATTLE_ONLY", "OFF_RULE"))
    assert result["provider"] == provider and result["file"] == "Probe.glb"
    blend = Path(result["blender"])
    assert blend.is_file() and blend.parent.joinpath("build.py").read_bytes() == Path(__file__).with_name("blender-model.py").read_bytes()
    assert (project / result["file"]).read_bytes() == blend.with_suffix(".glb").read_bytes()
    model = call("inspect", file=result["file"])
    assert model["triangles"] and (not real or len(model["meshes"]) == len(parts)), model
    call("schedule", op="configure", kind="plan", rule=dict(auto=False, priority=[dict(provider="Codex")]))
    reply.write_text(json.dumps(dict(title="Test", pitch="Orbit", tasks=[
        dict(name="Probe", kind="model", brief="A probe", role="hero")])))
    call("game", op="plan")
    reply.write_text(json.dumps(dict(name="Probe", parts=parts)))
    (root / "Codex.login").write_bytes(b"no")
    assert not call("schedule", op="queue")["jobs"][0]["route"]["candidates"]
    row = call("schedule", op="batch")["batch"][0]
    assert row["ok"] and row["provider"] == provider and row["file"] != result["file"], row
    assert Path(row["blender"]).is_file() and row["blender"] != str(blend)
    assert json.loads((project / "plan.json").read_text())["art"]["hero"] == row["file"]
    print("OK: Blender routing, validation, reference input, GLB import and queue binding",
          "real Blender" if real else "local fixture", model["triangles"], "triangles")


if os.name == "posix":
    with tempfile.TemporaryDirectory() as wd:
        check_planning(Path(wd))
    with tempfile.TemporaryDirectory() as wd:
        check_blender(Path(wd))

with tempfile.TemporaryDirectory() as wd:
    base=Path(wd)
    env=dict(os.environ,OP_NOVA_HOME=wd)
    command=[str(binary),"--project",str(base/"project")]
    def call(name,fail=False,**args):
        p=subprocess.run([*command,name,json.dumps(args)],capture_output=True,text=True,env=env,timeout=20)
        if fail:
            assert p.returncode!=0,p.stdout
            return p.stderr
        assert p.returncode==0,p.stderr
        return json.loads(p.stdout)
    def configure(kind,priority,auto=False,**opts):
        return call("schedule",op="configure",kind=kind,rule=dict(auto=auto,priority=[
            dict(provider=n,model=m) for n,m in priority]),**opts)
    def events():
        return sorted(json.loads(row) for file in base.glob("events-*") for row in file.read_text().splitlines())
    mapping={"Planner":"text","Pencil":"model","Art":"image","Rules":"battle","Busy":"model",
             "Malformed":"model","Off":"model","Changed":"model","Polish":"text","Backup":"model",
             "Tuner":"text","Starter":"text","SwapPlan":"text","SwapBattle":"battle"}
    tools=[dict(name=n,kind=k,command=sys.executable,args=[str(Path(__file__).resolve()),"worker",n],
                models=["first","second"]) for n,k in mapping.items()]
    tools.append(dict(name="Missing",kind="model",command=str(base/"unavailable")))
    (base/"tools.json").write_text(json.dumps(tools))
    (base/"settings.json").write_text(json.dumps(dict(provider=["Planner","Codex","Codex"],
                                                  model=["first","",""])))
    preview=call("schedule")
    assert preview["routes"]["plan"]["candidates"][0]["model"]=="first"
    assert preview["settings"]["rules"][2]["priority"]==[]
    configure("text",[("Polish","first")])
    configure("plan",[("Planner","first")])
    configure("battle",[("Rules","second")])
    configure("image",[("Art","first")])
    configure("model",[("Missing",""),("Off",""),("Malformed","first"),("Busy","first"),("Pencil","second")],
              disabled=["Off"],retry=True,workers=2)
    route=call("schedule")["routes"]["model"]
    assert route["skipped"]==[["Missing","未安装"],["Off","已停用"]]
    assert [t["provider"] for t in route["candidates"]]==["Malformed","Busy","Pencil"]
    call("game",op="save",brief="test-project-brief",dimension="3D")
    data=call("game",op="plan")
    assert data["provider"]=="Planner" and "plan" in data
    assert call("generate",kind="text",prompt="start")["provider"]=="Polish"
    (base/"rules.json").write_text(json.dumps(call("battle")["script"]))
    before=events()
    preview=call("schedule",op="queue")
    assert len(preview["jobs"])==3 and preview["jobs"][-1]["ids"]==[2,3]
    assert events()==before and not (base/"project/battle.draft.json").exists()
    pair = base / "parallel-check"
    pair.mkdir()
    rules_file = base / "design-requirements.json"
    rules_file.write_text(json.dumps([
        dict(text="3D 建模 RULE_MODEL",enabled=True),
        dict(text="原画 RULE_IMAGE",enabled=True),
        dict(text="战斗 RULE_BATTLE",enabled=True),
        dict(text="音效 RULE_AUDIO",enabled=True),
        dict(text="RULE_ALWAYS",enabled=True,always=True)
    ]))
    result=call("schedule",op="batch")
    rules_file.unlink()
    pair.rename(base / "parallel-done")
    log=events()
    assert result["completed"]==3,(result,log)
    assert [who for _,who,status,_ in log if status=="start" and mapping[who]=="model"]==["Malformed","Busy","Pencil"]
    assert all(who not in ["Off","Missing"] for _,who,_,_ in log)
    assert sorted(who for _,who,status,_ in log if status=="paired")==["Art","Pencil"],log
    stamps={(n,s):t for t,n,s,m in log}
    assert stamps["Rules","start"]>max(stamps["Pencil","end"],stamps["Art","end"])
    assert call("battle")["script"]["model"]=="小飞船.op" and not call("battle")["applied"]
    records=call("schedule",op="history")["history"]
    assert "test-project-brief" not in json.dumps(records) and "RULE_" not in json.dumps(records)
    assert [t["target"]["provider"] for t in next(r for r in records if r["kind"]==2)["attempts"]]==["Malformed","Busy","Pencil"]
    print("OK: ordered failover, distinct models, batch selection, parallel workers, shared draft, privacy")
    assert len(call("schedule",op="queue",indices=[1])["jobs"])==1
    call("schedule",op="batch",indices=[],fail=True)
    call("schedule",op="configure",retry=False)
    assert len(call("schedule")["routes"]["model"]["candidates"])==1
    before=events()
    call("generate",kind="model",prompt="bad",fail=True)
    assert len(events())==len(before)+1
    configure("model",[("Off","first")],retry=True)
    before=events()
    call("generate",kind="model",prompt="no provider",fail=True)
    assert before==events()
    configure("image",[("Google Flow","")])
    assert call("generate",kind="image",prompt="manual")["manual"]
    assert not call("schedule",reference_image=True)["routes"]["image"]["candidates"]
    configure("model",[("Changed","first"),("Backup","second")])
    call("generate",kind="model",prompt="race",fail=True)
    assert not any(r[1]=="Backup" for r in events())
    assert len(list((base/"project").glob("*.op")))==1
    print("OK: no-retry, disabled-only route, no silent web calls, reference support and concurrent edit guard")

    # A 3D draft in a 2D game must request a model, while the proposed battle
    # stays out of the playable draft and release until explicitly adopted.
    source=json.loads(subprocess.check_output([str(binary),"--project",str(base/"old"),"demo","2D"],env=env))["project"]
    command[-1]=source
    copy=base/"workbench"
    call("project",op="upgrade",destination=str(copy))
    command[-1]=str(copy)
    configure("model",[("Pencil","first")])
    configure("image",[("Art","first")])
    current=call("battle")["script"]
    proposal=dict(current,hp=current["hp"]-1)
    (base/"rules.json").write_text(json.dumps(proposal))
    call("game",op="save",brief="new draft",dimension="3D")
    assert call("game",op="plan")["draft"]
    assert [job["kind"] for job in call("schedule",op="queue")["jobs"]]==[2,1,3]
    result=call("schedule",op="batch")
    assert result["completed"]==3,result
    candidate=Path(result["batch"][-1]["proposal"])
    assert json.loads(candidate.read_bytes())["rules"]["hp"]==proposal["hp"]
    assert call("battle")["script"]==current and call("battle")["applied"]
    assert not (copy/"battle.draft.json").exists()
    assert call("game")["active"]["rules"]==current
    assert call("package",target="web")["dimension"]=="2D"
    call("battle",op="draft",script=proposal)
    call("battle",op="apply")
    assert call("game")["active"]["rules"]==call("battle")["script"]==proposal
    print("OK: 3D draft routing, isolated battle proposal, 2D release and explicit edits")

    # A draft from a configured tool stays separate until its exact review is accepted.
    command[-1]=str(base/"blank")
    call("project",op="create",template="blank")
    configure("plan",[("Starter","first")])
    call("game",op="save",brief="A game about dots",dimension="2D")
    item=call("game",op="plan")
    assert item["draft"] and call("game")["active"] is None
    draft=call("project",op="review",id=item["proposalId"])
    assert "scripts/main.js" in {f["path"] for f in draft["files"]}
    call("project",op="accept",id=item["proposalId"],expectedRevision=draft["expectedRevision"])
    assert call("game")["active"]["kind"]=="script"
    assert Path(call("package",target="web")["path"]).exists()

    command[-1]=str(base/"station")
    call("project",op="create",template="station")
    call("game",op="save",brief="private-brief")
    configure("text",[("Tuner","first")])
    target="content/bunker.json"
    path=base/"station"/target
    old=path.read_bytes()
    for prompt in ["wrong-file","changed-pack"]:
        call("project",op="propose",kind="generateBalance",file=target,prompt=prompt,fail=True)
        assert not call("project",op="proposals")["items"]
        assert path.read_bytes()==(old if prompt=="wrong-file" else old+b" ")
        path.write_bytes(old)
    item=call("project",op="propose",kind="generateBalance",file=target,prompt="More loot")
    compare=call("project",op="review",id=item["id"])
    assert path.read_bytes()==old and len(compare["fields"])==2
    call("project",op="accept",id=item["id"],expectedRevision=compare["expectedRevision"])
    assert path.read_bytes()==old.replace(b'"hp":70',b'"hp":100').replace(b'"qty":4',b'"qty":6')
    print("OK: playable draft, scoped balance prompts, conflicting edits, explicit approval and export")

    # A valid pack alone is insufficient. Unsupported games cannot send a prompt.
    command[-1]=str(base/"unsupported")
    call("project",op="create",template="blank")
    shutil.copytree(base/"station/content",base/"unsupported/content")
    shutil.copyfile(base/"station/web.json",base/"unsupported/web.json")
    before=events()
    call("project",op="propose",kind="generateBalance",file=target,prompt="no request",fail=True)
    call("project",op="propose",kind="balance",label="no proposal",edits=[
        dict(file=target,pointer="/enemies/0/hp",before=100,after=90)],fail=True)
    assert events()==before and not call("project",op="proposals")["items"]

    # A tool may take minutes. Replacing the directory, even with a backup
    # with the same project ID and source, must never retarget a running job.
    for kind,tool in [("plan","SwapPlan"),("battle","SwapBattle")]:
        a=base/"swap"
        command[-1]=str(a)
        call("project",op="create",template="blank")
        call("game",op="save",brief="engine test",dimension="2D")
        (base/"baseline.json").write_text(json.dumps(call("battle")["script"]))
        call("project",op="backup",destination=str(base/"other"))
        configure(kind,[(tool,"first")])
        def contents(root):
            return {p.relative_to(root):p.read_bytes() for p in root.rglob("*") if p.is_file()}
        before=contents(base/"other")
        if kind=="plan":
            call("game",op="plan",fail=True)
        else:
            call("generate",kind=kind,prompt="more HP",fail=True)
        assert (base/"saved-original").exists()
        assert contents(a)==before
        a.rename(base/("replacement-"+kind))
        (base/"saved-original").rename(base/("original-"+kind))
    print("OK: no tool call for incompatible games and no dispatch writes into replacement projects")
