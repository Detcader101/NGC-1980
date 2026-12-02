#!/usr/bin/env bash
# Bakes the native terrain (TerrainProfile::Native) into native/crates/ngc-world/data/native-ground.bin.
#   native/tools/terrain/bake.sh          write the asset
#   native/tools/terrain/bake.sh --check  only say whether the asset is current (exit 1 if stale)
# JOBS=<n> caps the build (default 4).
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$here"
cargo run --release -j "${JOBS:-4}" -p ngc-world --example terrain_bake -- "$@"
