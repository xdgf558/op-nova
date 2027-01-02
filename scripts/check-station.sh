#!/bin/bash
# Usage: bash scripts/check-station.sh [--unit | /path/to/op-nova]
# --unit is offline and works without an editor binary or browser install.
set -euo pipefail
if (( $# > 1 )); then
    echo "Usage: bash scripts/check-station.sh [--unit | /path/to/op-nova]" >&2
    exit 2
fi
bin="${1:-}"
if [[ -n "$bin" && "$bin" != --unit && "$bin" != /* ]]; then bin="$PWD/$bin"; fi
cd "$(dirname "$0")/.."
bin="${bin:-${CARGO_TARGET_DIR:-target}/release/op-nova}"
node --check scripts/flow-audio.cjs
node --check scripts/check-flow-audio.cjs
for suite in scripts/station/*.cjs; do
    node --unhandled-rejections=strict "$suite"
done
if [[ "$bin" == --unit ]]; then exit 0; fi
if [[ ! -x "$bin" || ! -f "$bin" ]]; then
    echo "Build the editor or pass its executable path: $bin" >&2
    exit 1
fi
"$bin" --version
node scripts/check-runtime.cjs "$bin"
node scripts/check-station-web.cjs "$bin"
node scripts/check-station-04.cjs "$bin"
node scripts/check-station-04.cjs "$bin" --workbench
node scripts/check-station-04.cjs "$bin" --workbench --tuning
node scripts/check-runtime-services.cjs "$bin"
node scripts/check-harbor.cjs "$bin"
node tools/station-map/check.cjs
