"""Exercise the packaged Windows GUI, MCP, CLI and game exports in a new user profile."""
from pathlib import Path
import os
import subprocess
import sys
import json
import tempfile
import tomllib
import zipfile

stage = Path("out/windows")
version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    with zipfile.ZipFile(stage / f"Station-Cat-v{version}-Windows-x64.zip") as archive:
        assert not archive.testzip()
        archive.extractall(folder)
    exe = folder / "Station Cat/Station Cat.exe"
    project = folder / "试用项目 Game"
    os.environ["OP_NOVA_HOME"] = str(folder / "settings")

    def run(*args, timeout=120):
        try:
            return subprocess.run([exe, "--project", project, *args], check=True, timeout=timeout,
                                  stdout=subprocess.PIPE).stdout
        except subprocess.CalledProcessError:
            for log in project.glob("Builds/*/work/build.log"):
                print(log.read_text(encoding="utf-8",errors="replace")[-1800:], flush=True)
            raise

    assert run("--help").startswith(f"Station Cat {version}".encode())
    project = Path(json.loads(run("demo", "3D"))["project"])
    subprocess.run([sys.executable, "scripts/integration.py", exe], check=True, timeout=90)
    subprocess.run([sys.executable, "scripts/check-dispatch.py", exe], check=True, timeout=120)
    print("Opening the native editor and presenting the first window frame", flush=True)
    run("gui", "--smoke-test")
    run("survival", "--auto", "--smoke-test")
    with zipfile.ZipFile(json.loads(run("survival-export"))["path"]) as archive:
        archive.extractall(folder / "standalone")
    subprocess.run([folder / "standalone/NovaSurvivor.exe","--smoke-test"],check=True,timeout=100)
    for mode in ("2D", "3D"):
        (project / "dimension.txt").write_text(mode + "\n", encoding="ascii")
        frame = stage / f"editor-{mode}.png"
        run("capture", frame.resolve(), "3", "small")
        assert frame.stat().st_size > 10000
        for target in ("web", "wechat", "windows", "linux", "android"):
            result = json.loads(run("package", json.dumps({"target": target})))
            assert result["battle"] and result["dimension"] == mode
            artifact = Path(result["path"])
            if target == "windows":
                subprocess.run([artifact, "--self-test"], check=True, timeout=60)
            elif target == "linux":
                with zipfile.ZipFile(artifact) as z:
                    assert z.read("Game").startswith(b"\x7fELF")
                    assert z.getinfo("Game").external_attr >> 16 & 0o111
            elif target == "android":
                assert result["signing"] == "debug"
                with zipfile.ZipFile(artifact) as z:
                    assert not z.testzip() and "classes.dex" in z.namelist()
                    assert "assets/battle.json" in z.namelist()
                    # Imported sprites keep the asset library's deduplicated file IDs.
                    actors = json.loads(z.read("assets/battle.json"))["actors"]
                    assert len(actors) == 4, actors
                    for actor in actors:
                        assert actor.endswith(".png" if mode == "2D" else ".mesh")
                        assert z.getinfo("assets/" + actor).file_size > 0
            else:
                with zipfile.ZipFile(artifact) as z:
                    assert not z.testzip() and "project.js" in z.namelist()
                    if target == "wechat":
                        assert "pages/play/play.wxml" in z.namelist()
                        assert not json.loads(z.read("project.config.json"))["appid"]
            print(mode, target, "OK", flush=True)
    # Exercise the workbench export path on the SDK-equipped runner as well.
    # Confirm the staged native game and APK survive the publish step.
    project = folder / "Workbench"
    run("project", json.dumps(dict(op="create", template="2D")))
    manifest = project / "nova.json"
    data = json.loads(manifest.read_bytes())
    data["version"] = "2.7.4-rc.8"
    manifest.write_text(json.dumps(data), encoding="utf-8")
    check = json.loads(run("project", json.dumps(dict(op="preflight"))))
    for target in ("windows", "android"):
        entry = next(v for v in check["targets"] if v["target"] == target)
        assert entry["ready"], entry
        info = json.loads(run("package", json.dumps(dict(target=target, projectId=check["projectId"],
                                                         expectedRevision=check["revision"])), timeout=240))
        artifact = Path(info["path"])
        assert info["build"]["version"] == data["version"]
        record = json.loads(run("project", json.dumps(dict(op="verifyBuild", id=info["build"]["id"]))))
        assert record["verified"] and Path(record["path"]) == artifact
        if target == "windows":
            subprocess.run([artifact, "--self-test"], check=True, timeout=60)
        else:
            assert info["build"]["signing"] == "debug"
            with zipfile.ZipFile(artifact) as z:
                assert not z.testzip() and "classes.dex" in z.namelist()
                xml = z.read("AndroidManifest.xml")
                assert any(data["version"].encode(codec) in xml for codec in ("utf-8", "utf-16-le"))
        print("Workbench", target, "packaged and verified", flush=True)
print("Windows editor passed")
