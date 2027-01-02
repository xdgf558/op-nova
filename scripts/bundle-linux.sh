#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/prepare.sh
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
cargo build --locked --release
app="out/linux/Station Cat"
mkdir -p "$app/Resources"
install -m755 "${CARGO_TARGET_DIR:-target}/release/op-nova" "$app/Station Cat"
cp out/players/NovaPlayer{.exe,-linux-x64} "$app/Resources/"
cp LICENSE THIRD_PARTY_NOTICES.txt "$app/Resources/"
cp assets/nova.png "$app/Resources/station-cat.png"
cp .deps/op/LICENSE "$app/Resources/LICENSE-OP"
cp .deps/op/vendor/jian/LICENSE "$app/Resources/LICENSE-Jian"
tar -C out/linux -czf "out/linux/Station-Cat-v$version-Linux-x64.tar.gz" "Station Cat"
