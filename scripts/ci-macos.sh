#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$PWD=/src"
export OP_NOVA_HOME="$(mktemp -d)"
test "$(uname -m)" = arm64
mkdir -p out/ci
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
scripts/prepare.sh
cargo fmt --check
bash scripts/check-station.sh --unit
scripts/bundle.sh
output="out/stationcat-$version"
app="$output/Station Cat.app"
bin="$app/Contents/MacOS/Station Cat"
for key in CFBundleName CFBundleDisplayName CFBundleExecutable; do
    test "$(plutil -extract "$key" raw "$app/Contents/Info.plist")" = "Station Cat"
done
test "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = studio.opforge.stationcat
for alias in op-nova op-forge; do
    test "$("$app/Contents/MacOS/$alias" --version)" = "$version"
done
test -s "$app/Contents/Resources/NovaPlayer.exe"
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
lipo "$bin" -verify_arch arm64
test -s "$app/Contents/Resources/NovaPlayer-linux-x64"
python3 scripts/integration.py "$bin"
python3 scripts/check-workbench.py "$bin"
python3 scripts/check-dispatch.py "$bin"
node scripts/check-runtime.cjs "$bin"
codesign --verify --strict --deep "$app"
cp "$output/Station-Cat-v$version-macOS-arm64.zip" out/ci/
git archive --format=tar.gz --prefix="station-cat-$version/" -o "out/ci/Station-Cat-v$version-source.tar.gz" HEAD
git rev-parse HEAD >out/ci/COMMIT
# Exercise the local handoff on stable versions without adding files to the
# desktop artifact or invoking a publication workflow.
if [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    python3 scripts/package-stationcat.py "$OP_NOVA_HOME/StationCat"
fi
