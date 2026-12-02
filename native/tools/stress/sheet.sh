#!/usr/bin/env bash
# An edge-case sheet of a unit, taken in the running program (native-briefs/edge1.md):
#   native/tools/stress/sheet.sh <unit> [set|all] [view] [--no-build]
# reads native/tools/stress/<unit>.views, runs the program once per state (`--show <unit> --show-pose <pose>
# --show-seq <views>`: every view of that state from one run) through tools/win-run.sh (its lock, its idle wait, its
# game hold), checks each run's log, then joins the pictures into contact sheets (sheet.mjs).
# The pictures: %USERPROFILE%\$NGC_DEST\shots\<unit>--<set>--<view>.png; the logs beside them in logs\; the status of
# every run in logs\status.tsv (unit, state, exit, views asked, pictures found, errors seen).
# NGC_DEST (default NGC-1980-edge), NGC_IDLE_WAIT (default 7200), JOBS (default 4) as win-run.sh takes them.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
native="$(cd "$here/../.." && pwd)"
unit="${1:?unit}"; set_="${2:-all}"; view="${3:-}"
build=1
for a in "$@"; do [ "$a" = "--no-build" ] && build=0; done
[ "$view" = "--no-build" ] && view=""
export NGC_DEST="${NGC_DEST:-NGC-1980-edge}" NGC_IDLE_WAIT="${NGC_IDLE_WAIT:-7200}" JOBS="${JOBS:-4}"
lin="${NGC_LINHOME:-/mnt/c/Users/jayjay}/$NGC_DEST"
mkdir -p "$lin/shots" "$lin/logs" "$lin/seq"
status="$lin/logs/status.tsv"
plan="$(node "$here/views.mjs" plan "$unit" "$set_" "$view")" || exit 1
while IFS=$'\t' read -r state pose seq n frames show yaw tag; do
  [ -n "$state" ] || continue
  log="$lin/logs/$tag.log"
  args=(--shot "C:\\Users\\jayjay\\$NGC_DEST\\shots\\$tag--end.png" --priority high --frames "$frames" --free
        --show "$show" --show-yaw "$yaw" --show-seq "$seq")
  [ "$pose" != "-" ] && args+=(--show-pose "$pose")
  nb=(--no-build); [ "$build" = 1 ] && nb=()
  echo "sheet: $tag: $n views ($pose)"
  touch "$lin/logs/$tag.start"
  bash "$native/tools/win-run.sh" "${nb[@]}" -- "${args[@]}" > "$log" 2>&1 < /dev/null
  code=$?
  build=0
  # (a picture is believed only when its log is clean: shader, validation and panic lines are listed)
  errs="$(grep -E -c 'wgsl|naga|ERROR|Validation|panicked' "$log")"
  got=0
  while IFS= read -r line; do
    f="${line##*\\}"; f="${f%% *}"
    [ -f "$lin/shots/$f" ] && [ "$lin/shots/$f" -nt "$lin/logs/$tag.start" ] && got=$((got + 1))
  done < <(grep -v -E '^(hold|start)' "$lin/seq/$tag.txt" | tr -d '\r')
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date +%H:%M)" "$unit" "$tag" "$code" "$n" "$got" "$errs" >> "$status"
  echo "sheet: $tag: exit $code, $got of $n pictures, $errs error lines"
  # exit 3 or 4: the screen was not free (a game, the keyboard): stop here, the rest of the plan is still to do
  if [ "$code" = 3 ] || [ "$code" = 4 ]; then echo "sheet: the screen is not free: stopped"; exit "$code"; fi
done <<< "$plan"
# the contact sheets of what is there
node "$here/sheet.mjs" "$unit" || true
