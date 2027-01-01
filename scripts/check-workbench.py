"""Exercise the public CLI with independent source, migrated, and build directories."""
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


def check(tmp):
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

    missing = tmp / "missing"
    call(missing, "project", fail=True)
    assert not missing.exists()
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
        dest = tmp / ("工作副本 " + mode)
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
        active = call(dest, "game")["active"]
        call(dest, "game", dict(op="save", brief="new draft", dimension="3D" if mode=="2D" else "2D"))
        new = call(dest, "game")
        assert new["active"] == active and new["draftChanged"] and new["projectId"] == project_id
        if mode == "station":
            for options in [[], ["map"]]:
                assert Path(call(dest, "preview", *options)["path"]).is_file()
        if mode in ("3D", "2D"):
            moves = json.loads(solutions.read_text(encoding="utf-8"))["solution"]
            final = call(dest, "battle", dict(op="simulate", actions=moves))
            assert final["outcome"] == 1 and final["state"]["hp"] == 33
        if mode not in ("survival", "blank"):
            info = call(dest, "package", {"target": "web"})
            with zipfile.ZipFile(info["path"]) as z:
                assert not z.testzip()
                assert not set(z.namelist()).intersection({"plan.json", "nova.json", "game.md", "game.json"})
            if mode in ("2D", "3D"):
                assert info["dimension"] == mode
        else:
            call(dest, "package", {"target": "web"}, fail=True)
        assert snapshot(source) == before
        print(mode, "migration and draft isolation passed", flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        check(Path(directory))
