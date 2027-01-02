"""Exercise the public CLI with independent source, migrated, and build directories."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

binary = Path(sys.argv[1]).resolve()
solutions = Path(__file__).resolve().parents[1] / "examples/orbital-defense/solution.json"


def snapshot(root):
    return {p.relative_to(root): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob("*") if p.is_file()}


def check_user_folders(home):
    # Simulate separate generations of projects and preferences without
    # reading the real user's home or letting a CI override mask discovery.
    config = home / "Library/Application Support" if sys.platform == "darwin" else home / "config"
    env = dict(os.environ, HOME=str(home), USERPROFILE=str(home), APPDATA=str(config),
               XDG_CONFIG_HOME=str(config))
    for key in ("OP_NOVA_HOME", "FORGE_HOME"):
        env.pop(key, None)

    def run(*args, **overrides):
        return json.loads(subprocess.check_output([binary, *args], env={**env, **overrides}, timeout=30))

    lab = home / "Documents/OP Nova/设计实验室"
    lab.mkdir(parents=True)
    (lab / "game.md").write_text("Original brief", encoding="utf-8")
    previous = config / "OP Forge"
    previous.mkdir(parents=True)
    (previous / "dispatch.json").write_text('{"workers": 3}', encoding="utf-8")
    assert run("game")["brief"] == "Original brief"
    assert run("providers")["selected"]["workers"] == 3
    assert not (home / "Documents/Station Cat").exists() and not (config / "Station Cat").exists()
    nova = config / "OP Nova"
    nova.mkdir()
    (nova / "dispatch.json").write_text('{"workers": 4}', encoding="utf-8")
    assert run("providers")["selected"]["workers"] == 4
    current = config / "Station Cat"
    current.mkdir()
    (current / "dispatch.json").write_text('{"workers": 1}', encoding="utf-8")
    assert run("providers")["selected"]["workers"] == 1
    assert run("providers", FORGE_HOME=str(previous))["selected"]["workers"] == 3
    assert run("providers", OP_NOVA_HOME=str(nova), FORGE_HOME=str(previous))["selected"]["workers"] == 4
    assert run("game")["brief"] == "Original brief"
    assert (lab / "game.md").read_bytes() == b"Original brief"
    print("Station Cat, OP Nova, OP Forge and explicit settings locations passed", flush=True)


def check(tmp):
    check_user_folders(tmp / "Old profile")
    def call(root, *args, fail=False):
        cmd = [binary, "--project", root]
        cmd += [json.dumps(v) if isinstance(v, dict) else v for v in args]
        p = subprocess.run(cmd, env={**os.environ, "OP_NOVA_HOME": str(tmp / "settings")},
                           capture_output=True, timeout=90)
        if fail:
            assert p.returncode != 0, args
            return
        assert p.returncode == 0, p.stderr.decode(errors="replace")
        return json.loads(p.stdout)

    # Local Station Cat builds must fail closed before fetching another
    # distribution's manifest or invoking its installation helper.
    local = tmp / "update-settings"
    for arg in ("--check-update", "--nova-install"):
        p = subprocess.run([binary, arg], env={**os.environ, "OP_NOVA_HOME": str(local)},
                           capture_output=True, timeout=10)
        assert p.returncode != 0 and b"Install Station Cat updates manually" in p.stderr, p
    assert not local.exists()
    print("Station Cat offline update isolation passed", flush=True)

    missing = tmp / "missing"
    call(missing, "project", fail=True)
    assert not missing.exists()
    for invalid in [2, None, "broken"]:
        call(missing, "project", dict(op="create", template=invalid), fail=True)
        assert not missing.exists()
    ordinary = tmp / "ordinary"
    ordinary.mkdir()
    (ordinary / "notes.txt").write_text("not a project", encoding="utf-8")
    before = snapshot(ordinary)
    call(ordinary, "project", dict(op="backup", destination=str(missing)), fail=True)
    assert not missing.exists() and snapshot(ordinary) == before
    # A new 0.5 project has a single editable script. A fresh duplicate
    # can preview, build, edit and restore without an accompanying draft.
    harbor = tmp / "Harbor"
    fresh = call(harbor, "project", dict(op="create", template="harbor"))
    assert fresh["kind"] == "script" and fresh["manifest"]["dimension"] == "2D"
    assert not fresh["draftChanged"] and not (harbor / "plan.json").exists()
    duplicate = tmp / "new-harbor"
    copied = call(harbor, "project", dict(op="duplicate", destination=str(duplicate)))
    assert copied["manifest"]["projectId"] != fresh["manifest"]["projectId"]

    def harbor_project(**kw):
        return call(duplicate, "project", kw)

    catalog = harbor_project(op="index")
    assert not catalog["issues"]
    script = next(f for f in catalog["files"] if f["path"] == "scripts/main.js")
    assert {f["path"] for f in script["dependencies"]} == {"audio/load.wav", "audio/ship.wav"}
    saved = harbor_project(op="snapshot", note="First shift")["id"]
    entry = duplicate / "scripts/main.js"
    original = entry.read_bytes()
    edit = original.replace(b"GOAL = 90", b"GOAL = 80")
    assert edit != original
    entry.write_bytes(edit)
    preview = Path(call(duplicate, "preview")["path"])
    info = call(duplicate, "package", {"target": "web"})
    assert preview.read_bytes() == Path(info["preview"]).read_bytes()
    verify = dict(op="verifyBuild", id=info["build"]["id"])
    assert harbor_project(**verify)["verified"]
    with zipfile.ZipFile(info["path"]) as z:
        assert not z.testzip() and edit in z.read("game.js")
        for key in ("audio/load.wav", "audio/ship.wav"):
            assert (harbor / key).read_bytes() == z.read(key)
    revision = harbor_project(op="diff", snapshot=saved)["currentRevision"]
    harbor_project(op="restore", snapshot=saved, expectedRevision=revision)
    assert original == entry.read_bytes() == (harbor / "scripts/main.js").read_bytes()
    assert harbor_project(**verify)["verified"]
    print("Harbor Shift source, editable duplicate, preview, build and restore passed", flush=True)
    seen = set()
    kinds = dict(station="script", gallery="gallery", survival="survival",
                 blank="empty", **{"2D": "battle", "3D": "battle"})
    for mode, kind in kinds.items():
        source = tmp / mode
        if mode == "gallery":
            call(source, "init")
        elif mode in ("survival", "blank"):
            source.mkdir()
            if mode == "survival":
                (source / "survival.json").write_bytes(b"{}")
            else:
                (source / "game.md").write_bytes(b"")
        else:
            source = Path(call(source, "demo", mode)["project"])
        before = snapshot(source)
        backup = tmp / ("legacy-backup-" + mode)
        call(source, "project", dict(op="backup", destination=str(backup)))
        assert call(backup, "project")["kind"] == kind
        call(source, "project", dict(op="rename", name="no"), fail=True)
        assert snapshot(source) == before
        if mode != "gallery":
            fresh = tmp / ("new-" + mode)
            create = dict(op="create", name="测试 " + mode, template=mode)
            made = call(fresh, "project", create)
            call(fresh, "project", create, fail=True)
            assert made["kind"] == kind and made["manifest"]["name"] == create["name"]
            identity = made["manifest"]["projectId"]
            assert identity and identity not in seen
            seen.add(identity)
            rename = dict(op="rename", projectId=identity, name="工程 " + mode)
            call(fresh, "project", {**rename, "projectId": "unknown"}, fail=True)
            call(fresh, "project", {**rename, "projectId": 7}, fail=True)
            assert call(fresh, "project")["manifest"] == made["manifest"]
            updated = call(fresh, "project", rename)
            assert updated["manifest"] == {**made["manifest"], "name": rename["name"]}
            (fresh / ".forge" / "key.txt").write_bytes(b"private")
            tree = snapshot(fresh)
            for op in ["duplicate", "backup"]:
                out = tmp / (op + "-" + mode)
                copy = dict(op=op, destination=str(out))
                result = call(fresh, "project", copy)
                assert result["kind"] == kind and not (out / ".forge" / "key.txt").exists()
                if op == "backup":
                    assert result["manifest"] == updated["manifest"]
                else:
                    assert result["manifest"]["projectId"] not in seen
                    assert result["manifest"]["name"] == out.name
                seen.add(result["manifest"]["projectId"])
                assert result == call(out, "project")
                call(fresh, "project", copy, fail=True)
                assert snapshot(fresh) == tree
            if mode == "station":
                web = fresh / "web.json"
                config = json.loads(web.read_text(encoding="utf-8"))
                excluded = fresh / "web/Builds"
                excluded.mkdir()
                (fresh / "web/scene.js").rename(excluded / "scene.js")
                config["scripts"][0] = "Builds/scene.js"
                web.write_text(json.dumps(config), encoding="utf-8")
                assert Path(call(fresh, "preview")["path"]).is_file()
                before_copy = snapshot(fresh)
                platforms = call(fresh, "project", dict(op="preflight"))["targets"]
                web_target = next(p for p in platforms if p["target"] == "web")
                assert not web_target["ready"] and "web/Builds/scene.js" in web_target["problem"]
                assert len([p for p in platforms if p["ready"]]) == 1
                call(fresh, "package", dict(target="web"), fail=True)
                assert not (fresh / "Builds").exists() and snapshot(fresh) == before_copy
                for op in ["duplicate", "backup"]:
                    call(fresh, "project", dict(op=op, destination=str(missing)), fail=True)
                    assert not missing.exists() and snapshot(fresh) == before_copy
        dest = tmp / ("工作副本 " + mode)
        call(source, "project", dict(op="index"), fail=True)
        legacy = call(source, "project")
        assert legacy["format"] == "legacy" and legacy["kind"] == kind
        request = {"op": "upgrade", "destination": str(dest)}
        result = call(source, "project", request)
        call(source, "project", request, fail=True)
        assert snapshot(source) == before
        assert result["format"] == "workbench" and not result["draftChanged"]
        assert result["kind"] == kind and result["manifest"]["schemaVersion"] == 1
        project_id = result["manifest"]["projectId"]
        assert project_id and project_id not in seen
        seen.add(project_id)
        prior = snapshot(dest)
        index = call(dest, "project", dict(op="index"))
        assert snapshot(dest) == prior and index == call(dest, "project", dict(op="index"))
        assert index["projectId"] == project_id and index["kind"] == kind
        files = {r["path"]: r for r in index["files"]}
        assert len({f["id"] for f in index["files"]}) == len(files)
        assert not any(e["level"] == "error" for e in index["issues"]), index["issues"]
        for name, entry in files.items():
            assert "\\" not in name and not name.startswith((".", "Builds/"))
            assert entry["revision"] == prior[Path(name)]
            for link in entry["dependencies"]:
                assert dict(path=name, role=link["role"]) in files[link["path"]]["usedBy"]
        if mode == "station":
            assert {"script", "station"} <= set(index["modules"])
            assert "content/bunker.json" in {d["path"] for d in files["content/camp.json"]["dependencies"]}
        active = call(dest, "game")["active"]
        call(dest, "game", dict(op="save", brief="new draft", dimension="3D" if mode=="2D" else "2D"))
        new = call(dest, "game")
        assert new["active"] == active and new["draftChanged"] and new["projectId"] == project_id
        history = dest / ".forge/history"
        assert not call(dest, "project", {"op": "history"})["snapshots"]
        assert not history.exists()
        call(dest, "project", dict(op="snapshot", projectId="other"), fail=True)
        point = call(dest, "project", dict(op="snapshot", note="测试版本", projectId=project_id))
        assert point["cause"] == "manual"
        assert len(point["id"]) == 64 and point["note"] == "测试版本"
        brief = dest / "game.md"
        intended = brief.read_bytes()
        query = dict(op="diff", snapshot=point["id"])
        restore = dict(op="restore", snapshot=point["id"])
        brief.write_bytes(b"other")
        review = call(dest, "project", query)
        assert [c["path"] for c in review["changes"]] == ["game.md"]
        assert review["changes"][0]["excerpt"]["current"] == "other"
        call(dest, "project", restore, fail=True)
        brief.write_bytes(b"external")
        call(dest, "project", dict(restore, expectedRevision=review["currentRevision"]), fail=True)
        assert brief.read_bytes() == b"external"
        live = call(dest, "project", query)
        result = call(dest, "project", dict(restore, expectedRevision=live["currentRevision"]))
        assert brief.read_bytes() == intended and result["changed"] == 1
        saved = call(dest, "project", {"op": "history"})["snapshots"]
        assert result["safetySnapshot"] == saved[0]["id"] and saved[0]["cause"] == "beforeRestore"
        assert not call(dest, "project", query)["changes"]
        assert call(dest, "game")["active"] == active
        if mode == "station":
            for options in [[], ["map"]]:
                assert Path(call(dest, "preview", *options)["path"]).is_file()
            audio = dest / "audio"
            audio.mkdir(exist_ok=True)
            for name in ["tape.WAV", "TAPE.mp3", "._private.wav", "notes.txt"]:
                (audio / name).write_bytes(b"test")
            call(dest, "package", {"target": "web"}, fail=True)
            (audio / "TAPE.mp3").unlink()
        if mode in ("3D", "2D"):
            moves = json.loads(solutions.read_text(encoding="utf-8"))["solution"]
            final = call(dest, "battle", dict(op="simulate", actions=moves))
            assert final["outcome"] == 1 and final["state"]["hp"] == 33
        before_check = snapshot(dest)
        call(dest, "project", dict(op="preflight", projectId=False), fail=True)
        check = call(dest, "project", dict(op="preflight", projectId=project_id))
        assert check["kind"] == kind and check["draftChanged"]
        assert len(check["sourceHash"]) == len(check["revision"]) == 64
        assert not call(dest, "project", dict(op="builds"))["items"]
        assert snapshot(dest) == before_check and not (dest / "Builds").exists()
        targets = {t["target"]: t for t in check["targets"]}
        assert len(targets) == 8 and targets["web"]["ready"] == (mode not in ("survival", "blank"))
        for t in targets.values():
            assert t["ready"] == (not t["problem"]) and (t["enabled"] or not t["ready"])
        if mode not in ("survival", "blank"):
            request = dict(target="web", projectId=project_id, expectedRevision=check["revision"])
            call(dest, "package", dict(request, projectId="different"), fail=True)
            brief.write_bytes(b"changed")
            call(dest, "package", request, fail=True)
            brief.write_bytes(intended)
            assert not (dest / "Builds").exists()
            info = call(dest, "package", request)
            output = Path(info["path"])
            record = info["build"]
            assert record["projectId"] == project_id and record["sourceHash"] == check["sourceHash"]
            assert record["version"] == check["version"] and record["engineVersion"] == check["engineVersion"]
            assert record["id"] == output.parent.name and record["artifact"] == output.name
            assert output.parent.parent.resolve() == (dest / "Builds").resolve()
            assert not list(output.parent.parent.glob(".publishing-*"))
            assert record["bytes"] == output.stat().st_size and record["files"] == 1
            assert record["sha256"] == hashlib.sha256(output.read_bytes()).hexdigest()
            assert call(dest, "project", dict(op="builds")) == dict(items=[record], unreadable=0)
            assert call(dest, "project", dict(op="preflight")) == check
            verify = dict(op="verifyBuild", id=record["id"])
            assert call(dest, "project", verify) == dict(path=info["path"], verified=True, id=record["id"])
            for key in ("preview", "mapEditor", "folder"):
                if info.get(key):
                    path = Path(info[key])
                    assert path.parent == output.parent and path.exists()
            assert json.loads((output.parent / "build.json").read_bytes()) == info
            with zipfile.ZipFile(info["path"]) as z:
                assert not z.testzip()
                assert all(".forge" not in name for name in z.namelist())
                assert not set(z.namelist()).intersection({"plan.json", "nova.json", "game.md", "game.json"})
                if mode == "station":
                    assert z.read("audio/tape.WAV") == b"test"
                    assert not set(z.namelist()).intersection({"audio/._private.wav", "audio/notes.txt"})
                    def profile(source):
                        js = source.split("window.__OP_NOVA_BOOT__(", 1)[1]
                        return json.JSONDecoder().raw_decode(js)[0]["runtime"]
                    identity = dict(projectId=project_id, saveVersion=1)
                    assert profile(z.read("game.js").decode("utf-8")) == dict(identity, mode="release")
                    html = Path(info["preview"]).read_text(encoding="utf-8")
                    data = html.rsplit("base64,", 1)[1].split('"', 1)[0]
                    assert profile(base64.b64decode(data).decode("utf-8")) == dict(identity, mode="preview")
                    assert not (tmp / "settings" / "saves").exists()
            if mode in ("2D", "3D"):
                assert info["dimension"] == mode
            output.write_bytes(b"corrupted")
            call(dest, "project", verify, fail=True)
            output.unlink()
            call(dest, "project", verify, fail=True)
            (output.parent / "build.json").write_bytes(b"{")
            assert call(dest, "project", dict(op="builds")) == dict(items=[], unreadable=1)
            assert call(dest, "project", dict(op="preflight")) == check
            if mode == "station":
                host = {"darwin": "macos", "win32": "windows", "linux": "linux"}[sys.platform]
                assert targets[host]["ready"]
                native = call(dest, "package", dict(request, target=host))
                path = Path(native["path"])
                record = native["build"]
                assert record["sourceHash"] == check["sourceHash"]
                assert call(dest, "project", dict(op="verifyBuild", id=record["id"]))["verified"]
                if host == "macos":
                    subprocess.run(["codesign", "--verify", "--strict", path], check=True)
                    player = path / "Contents/MacOS/NovaGame"
                    assert os.access(player, os.X_OK)
                    player.chmod(0o600)
                    call(dest, "project", dict(op="verifyBuild", id=record["id"]), fail=True)
                else:
                    with zipfile.ZipFile(path) as z:
                        assert not z.testzip()
                        assert ("NovaGame.exe" if host == "windows" else "NovaGame") in z.namelist()
                        assert "Resources/project.json" in z.namelist()
                        assert not any(".forge" in n or "private.wav" in n for n in z.namelist())
        else:
            call(dest, "package", {"target": "web"}, fail=True)
        assert snapshot(source) == before
        print(mode, "migration and draft isolation passed", flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        check(Path(directory))
