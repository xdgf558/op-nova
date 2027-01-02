"""Assemble local Station Cat deliverables from one Git commit on Apple silicon."""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
NAME = "Station Cat"
APP = f"{NAME}.app"
CLI_ALIASES = ("op-nova", "op-forge")
PLAYERS = {"NovaPlayer.exe": "Windows", "NovaPlayer-linux-x64": "Linux"}
LICENSES = ("LICENSE", "LICENSE-OP", "LICENSE-Jian", "THIRD_PARTY_NOTICES.txt")


def check(valid, reason):
    if not valid:
        raise SystemExit(reason)


def digest(file):
    h = hashlib.sha256()
    with file.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def check_x64(stream, system):
    # Confirm the architecture before copying a native template or editor.
    header = stream.read(4096)
    if system == "Linux":
        valid = header.startswith(b"\x7fELF\x02\x01\x01") and header[18:20] == b"\x3e\x00"
    else:
        pe = int.from_bytes(header[60:64], "little")
        valid = (header.startswith(b"MZ") and header[pe:pe+6] == b"PE\0\0\x64\x86"
                 and header[pe+24:pe+26] == b"\x0b\x02")
    check(len(header) == 4096 and valid, f"Expected a {system} x64 executable")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def publish(folder, dest):
    # macOS RENAME_EXCL refuses existing files, directories and dangling links
    # even if another export creates the destination during the last step.
    rename = ctypes.CDLL(None, use_errno=True).renamex_np
    rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(os.fsencode(folder), os.fsencode(dest), 0x4):
        code = ctypes.get_errno()
        raise OSError(code, os.strerror(code), dest)


def archive(folder, dest, *, application=False):
    # Preserve the executable and only the known relative CLI aliases.
    with zipfile.ZipFile(dest, "x", zipfile.ZIP_DEFLATED) as out:
        for file in sorted(folder.rglob("*")):
            relative = file.relative_to(folder).as_posix()
            name = f"{folder.name}/{relative}" if application else relative
            if file.is_symlink():
                check(application and relative in {f"Contents/MacOS/{alias}" for alias in CLI_ALIASES}
                      and os.readlink(file) == NAME, f"Unexpected link {file}")
                info = zipfile.ZipInfo(name)
                info.create_system = 3
                info.external_attr = file.lstat().st_mode << 16
                out.writestr(info, NAME.encode())
            elif file.is_file():
                out.write(file, name)
            else:
                check(file.is_dir(), f"Unexpected file {file}")


def build_mac(source, work, dist, version, players):
    (source / "out/players").mkdir(parents=True)
    for name, system in PLAYERS.items():
        player = players / name
        check(player.is_file() and not player.is_symlink(), f"Missing regular player {player}")
        with player.open("rb") as f:
            check_x64(f, system)
        shutil.copyfile(player, source / "out/players" / name)

    # Reuse prepared dependencies only. Compile the committed source in a new
    # directory, away from any prior .app, local assets and project folders.
    cached = ROOT / ".deps/op"
    if (cached / ".ready").is_file():
        shutil.copytree(cached, source / ".deps/op")
    env = dict(os.environ, OP_NOVA_HOME=str(work / "settings"),
               CARGO_TARGET_DIR=str(work / "cargo"))
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join([
        f"--remap-path-prefix={source}=/src", f"--remap-path-prefix={work}=/build",
        f"--remap-path-prefix={Path.home()}=/home",
    ])
    subprocess.run(["bash", "scripts/bundle.sh"], cwd=source, env=env, check=True)
    app = source / "out" / f"stationcat-{version}" / APP
    package = dist / f"Station-Cat-v{version}-macOS-arm64.zip"
    archive(app, package, application=True)
    subprocess.run(["/usr/bin/ditto", "-x", "-k", package, dist], check=True)

    # All sample games are created using the editor extracted from the ZIP.
    extracted = dist / APP
    subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", extracted], check=True)
    contents = extracted / "Contents"
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    check(info["CFBundleShortVersionString"] == version and
          info["CFBundleIdentifier"] == "studio.opforge.stationcat" and
          all(info[key] == NAME for key in ("CFBundleName", "CFBundleDisplayName", "CFBundleExecutable")),
          "Wrong macOS bundle")
    exe = contents / "MacOS" / NAME
    for alias in CLI_ALIASES:
        check(os.readlink(exe.parent / alias) == NAME, f"Broken CLI link {alias}")
    check(subprocess.check_output([exe, "--version"], env=env, text=True).strip() == version,
          "Editor version mismatch")
    for name in PLAYERS:
        check(digest(contents / "Resources" / name) == digest(players / name), "Player mismatch")
    return exe, env


def include_editors(editors, dist, version, revision):
    def compare_resource(system, name, other):
        local = (dist / APP / "Contents/Resources" / name).read_bytes()
        # Git may check out the root license and notices with CRLF on Windows.
        if name in LICENSES:
            local, other = (data.replace(b"\r\n", b"\n") for data in (local, other))
        check(local == other, f"{system} {name} mismatch")

    expected = (*PLAYERS, *LICENSES)
    for system, suffix in (("Windows", "zip"), ("Linux", "tar.gz")):
        marker = editors / f"{system.upper()}_COMMIT"
        check(marker.read_text(encoding="ascii").strip() == revision, f"{system} commit mismatch")
        file = dist / f"Station-Cat-v{version}-{system}-x64.{suffix}"
        shutil.copyfile(editors / file.name, file)
        resources = {f"{NAME}/Resources/{name}" for name in expected}
        if system == "Windows":
            with zipfile.ZipFile(file) as z:
                entries = {f"{NAME}/{NAME}.exe"} | resources
                check(sorted(z.namelist()) == sorted(entries) and not z.testzip()
                      and not any(stat.S_ISLNK(f.external_attr >> 16) for f in z.infolist()),
                      "Unexpected Windows archive")
                with z.open(f"{NAME}/{NAME}.exe") as exe:
                    check_x64(exe, system)
                for name in expected:
                    compare_resource(system, name, z.read(f"{NAME}/Resources/{name}"))
        else:
            with tarfile.open(file, "r:gz") as tar:
                entries = {f"{NAME}/{NAME}", f"{NAME}/Resources/station-cat.png"} | resources
                files = [member.name for member in tar if member.isfile()]
                check(sorted(files) == sorted(entries) and all(
                    f.isfile() or (f.isdir() and f.name in (NAME, f"{NAME}/Resources"))
                    for f in tar), "Unexpected Linux archive")
                exe = tar.getmember(f"{NAME}/{NAME}")
                check(exe.mode & 0o111, "Linux editor lacks execute permission")
                with tar.extractfile(exe) as binary:
                    check_x64(binary, system)
                for name in expected:
                    compare_resource(system, name, tar.extractfile(f"{NAME}/Resources/{name}").read())


def samples(exe, env, work, dist, version):
    examples = work / "examples"
    examples.mkdir()
    for template, title in (("harbor", "潮汐港"), ("station", "四号地堡")):
        project = work / template

        def call(command="project", **args):
            data = subprocess.check_output([exe, "--project", project, command, json.dumps(args)],
                                           env=env, cwd=work, timeout=120)
            return json.loads(data)

        call(op="create", template=template, name=title)
        pre = call(op="preflight")
        result = call("package", target="web", projectId=pre["projectId"],
                      expectedRevision=pre["revision"])
        build = result["build"]
        record = call(op="verifyBuild", id=build["id"])
        check(record["verified"] and build["engineVersion"] == version
              and build["sourceHash"] == pre["sourceHash"], f"Invalid {template} build")
        web = dist / f"{title}-Web.zip"
        shutil.copyfile(result["path"], web)
        check(digest(web) == build["sha256"], f"Damaged {template} ZIP")
        with zipfile.ZipFile(web) as game:
            check(not game.testzip() and "index.html" in game.namelist(), "Invalid Web export")
            if template == "station":
                (dist / "station.js").write_bytes(game.read("station.js"))
                shutil.copyfile(result["mapEditor"], dist / "地图工坊.html")
        shutil.copyfile(result["preview"], dist / f"{title}试玩.html")
        copy = examples / title
        call(op="backup", destination=str(copy))
        saved = json.loads(subprocess.check_output(
            [exe, "--project", copy, "project", '{"op":"preflight"}'], env=env, cwd=work, timeout=120))
        manifest = json.loads((copy / "nova.json").read_bytes())
        check(saved["sourceHash"] == pre["sourceHash"] and saved["projectId"] == pre["projectId"]
              and manifest["name"] == title, "Sample backup mismatch")
    archive(examples, dist / "可编辑示例.zip")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path, help="New directory in an existing parent")
    parser.add_argument("--players", type=Path, default=ROOT / "out/players")
    parser.add_argument("--editors", type=Path, help="Trusted, extracted Windows and Linux CI artifacts")
    args = parser.parse_args()
    check(platform.system() == "Darwin" and platform.machine() == "arm64", "Apple silicon required")
    dest = args.destination.absolute()
    check(dest.parent.is_dir() and not os.path.lexists(dest), f"Use a new destination: {dest}")
    check(Path(git("rev-parse", "--show-toplevel")).resolve() == ROOT, "Use the Station Cat Git checkout")
    check(not git("status", "--porcelain", "--untracked-files=no"), "Commit tracked changes first")
    revision = git("rev-parse", "HEAD")
    manifest = git("show", f"{revision}:Cargo.toml")
    match = re.search(r'^version = "([0-9]+\.[0-9]+\.[0-9]+)"$', manifest, re.MULTILINE)
    check(match, "A stable x.y.z version is required")
    version = match.group(1)
    prefix = f"station-cat-{version}/"

    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR"), prefix="nova-") as tmp, \
            tempfile.TemporaryDirectory(dir=dest.parent, prefix=".stationcat-") as output:
        work = Path(tmp).resolve()
        dist = Path(output) / "dist"
        dist.mkdir()
        sources = dist / f"Station-Cat-v{version}-source.zip"
        git("archive", "--format=zip", f"--prefix={prefix}", "-o", sources, revision)
        subprocess.run(["/usr/bin/ditto", "-x", "-k", sources, work], check=True)
        source = work / prefix
        exe, env = build_mac(source, work, dist, version, args.players)
        if args.editors:
            include_editors(args.editors, dist, version, revision)
        samples(exe, env, work, dist, version)
        shutil.copyfile(source / "docs/station-05-start.md", dist / "开始使用.md")
        metadata = {
            "version": version, "commit": revision, "tree": git("rev-parse", f"{revision}^{{tree}}"),
            "editors": ["macOS-arm64"] + (["Windows-x64", "Linux-x64"] if args.editors else []),
            "players": {name: digest(exe.parent.parent / "Resources" / name) for name in PLAYERS},
        }
        (dist / "BUILD.json").write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
        sums = "".join(f"{digest(f)}  {f.name}\n" for f in sorted(dist.iterdir()) if f.is_file())
        (dist / "SHA256SUMS").write_text(sums, encoding="utf-8")
        subprocess.run(["/usr/bin/shasum", "-a", "256", "-c", "SHA256SUMS"], cwd=dist, check=True)
        publish(dist, dest)
        print(f"Station Cat {version} {revision} → {dest}")


if __name__ == "__main__":
    main()
