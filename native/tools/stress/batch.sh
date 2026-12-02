#!/usr/bin/env bash
# The edge-case sheets of several units, one after the other (each unit's .views file is read when its turn comes):
#   native/tools/stress/batch.sh [--build] uh1h f14a fa18a m151 m60a3
# Stops at the first unit whose runs found the screen not free (sheet.sh's exit 3 / 4); its status lines say how far.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
nb=--no-build
if [ "${1:-}" = "--build" ]; then nb=""; shift; fi
for u in "$@"; do
  [ -f "$here/$u.views" ] || { echo "batch: no $u.views: skipped"; continue; }
  bash "$here/sheet.sh" "$u" all $nb
  code=$?
  nb=--no-build
  if [ "$code" = 3 ] || [ "$code" = 4 ]; then echo "batch: stopped at $u (exit $code)"; exit "$code"; fi
done
echo "batch: done"
