"""Build the native editor with the Windows SDK, MSVC Rust and LLVM."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
if sys.platform != "win32":
    raise SystemExit("Run this build on Windows x64")
version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
stage = root / "out/windows"
app = stage / "Station Cat"
resources = app / "Resources"
resources.mkdir(parents=True, exist_ok=True)
sdk = Path(os.environ["ProgramFiles(x86)"]) / "Windows Kits/10/bin"
rc = max(sdk.glob("10.*/x64/rc.exe"), key=lambda p: tuple(map(int, p.parents[1].name.split("."))))
script = stage / "nova.rc"
numeric = ",".join(str(int(n)) for n in version.split("-")[0].split("+")[0].split("."))
script.write_text(fr'''1 ICON "assets/nova.ico"
1 VERSIONINFO
FILEVERSION {numeric},0
PRODUCTVERSION {numeric},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Station Cat\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "InternalName", "Station Cat\0"
      VALUE "OriginalFilename", "Station Cat.exe\0"
      VALUE "ProductName", "Station Cat\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
''', encoding="ascii")
res = stage / "nova.res"
subprocess.run([rc, "/nologo", "/fo", res, script], check=True)
subprocess.run(["cargo", "rustc", "--release", "--locked", "--bin", "op-nova", "--",
                "-C", f"link-arg={res}"], check=True)
exe = app / "Station Cat.exe"
shutil.copyfile(Path(os.getenv("CARGO_TARGET_DIR", "target")) / "release/op-nova.exe", exe)
for player in ["NovaPlayer.exe","NovaPlayer-linux-x64"]:
    shutil.copyfile(root / "out/players" / player, resources / player)
for src, dest in [("LICENSE", "LICENSE"), ("THIRD_PARTY_NOTICES.txt", "THIRD_PARTY_NOTICES.txt"),
                  (".deps/op/LICENSE", "LICENSE-OP"), (".deps/op/vendor/jian/LICENSE", "LICENSE-Jian")]:
    shutil.copyfile(src, resources / dest)
archive = stage / f"Station-Cat-v{version}-Windows-x64.zip"
with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as output:
    for path in [exe, *[resources / f for f in ["NovaPlayer.exe", "NovaPlayer-linux-x64", "LICENSE", "LICENSE-OP", "LICENSE-Jian", "THIRD_PARTY_NOTICES.txt"]]]:
        output.write(path, path.relative_to(stage).as_posix())
print(archive)
