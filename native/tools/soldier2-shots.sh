#!/usr/bin/env bash
# soldier2: the pictures of the new soldier in the program (findings docs/ngc1980/findings/native-soldier2.md, goal 4).
#   native/tools/soldier2-shots.sh LOGDIR [name ...]     every run below (or those named), one at a time
# Each run goes through win-run.sh (its lock, the idle keyboard, the user's games), lands in
# %USERPROFILE%\NGC-1980-soldier2 and writes its picture into its shots folder; its stdout goes to LOGDIR/<name>.log
# (read it for wgsl / naga / ERROR / Validation / panicked before believing the picture).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
logs="${1:?LOGDIR}"
shift
mkdir -p "$logs"
export NGC_DEST=NGC-1980-soldier2 NGC_IDLE_WAIT="${NGC_IDLE_WAIT:-7200}" JOBS="${JOBS:-4}"
export WSLENV="${WSLENV:+$WSLENV:}NGC_SOLDIER_BODY:NGC_SOLDIER_POSE"
profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
shots="$profile\\NGC-1980-soldier2\\shots"
built=0
want() { [ $# -eq 0 ] && return 0; for w in "${ONLY[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
ONLY=("$@")
run() { # name, frames, NGC_SOLDIER_BODY, NGC_SOLDIER_POSE, game arguments...
  local name="$1" frames="$2" body="$3" pose="$4"
  shift 4
  if [ ${#ONLY[@]} -gt 0 ] && ! want "$name"; then return; fi
  local nb=()
  [ "$built" = 1 ] && nb=(--no-build)
  echo "== $name $(date -u +%H:%M:%S)"
  NGC_SOLDIER_BODY="$body" NGC_SOLDIER_POSE="$pose" "$here/win-run.sh" "${nb[@]}" -- \
    --shot "$shots\\$name.png" --priority high --frames "$frames" "$@" > "$logs/$name.log" 2>&1
  local rc=$?
  [ $rc = 0 ] && built=1
  echo "   exit $rc; $(grep -ciE 'wgsl|naga|ERROR|Validation|panicked' "$logs/$name.log") suspicious lines"
}
# (in the order they matter: the postures, the game's own place old against new, then the rest)
# the postures: aimed, crouched, crouched aimed, prone (the line-up west of the old figure), front and side
run s2-lineup-front 600 new ready --show marine2-lineup --free --cam -1493.3,10.6,1535.8,-1493.3,10.05,1530
# the game's own place where a Marine stands (the pad), the default (new) against NGC_SOLDIER_BODY=old; the same
# camera as evidence/native-app-people/people-01 (the frame's cost compares the two)
run s2-pad-new 600 new ready --free --cam -1490.8,10.6,1532.9,-1490,10.35,1530
run s2-pad-old 600 old ready --free --cam -1490.8,10.6,1532.9,-1490,10.35,1530
# beside the old at 3 m: front, three-quarter, the side from the west (the new one nearer)
run s2-beside-front 600 new ready --show marine2 --free --cam -1490.6,10.55,1533.4,-1490.6,10.3,1530
run s2-beside-q3 600 new ready --show marine2 --free --cam -1488.1,10.6,1532.5,-1490.6,10.3,1530
run s2-beside-side 600 new ready --show marine2 --free --cam -1494.4,10.45,1530.4,-1490.6,10.3,1530
# the walk from the side (south of the line), four moments
run s2-walk-470 470 new ready --show marine2-walk --free --cam -1490.5,10.4,1534.2,-1490.5,10.2,1527.5
# aimed close (the face at the stock, the brim)
run s2-aim-close 600 new aim --show marine2 --free --cam -1490.2,10.75,1531.0,-1491.2,10.85,1530.1
run s2-lineup-side 600 new ready --show marine2-lineup --free --cam -1500.2,10.3,1533.0,-1493.6,9.95,1530
# the three levels: 3 m is above; 30 m (middle) and 150 m (far)
run s2-far30 600 new ready --show marine2 --free --cam -1490.6,11.2,1560,-1490.6,10.3,1530
run s2-far150 600 new ready --show marine2 --free --cam -1490.6,14.0,1680,-1490.6,10.3,1530
# (the first 150 m camera, 5 m over the grass, had the pad hidden by bushes and trees: from above instead)
run s2-far150-high 600 new ready --show marine2 --free --cam -1490.6,40.0,1672,-1490.6,9.6,1530
for f in 420 520 570; do
  run s2-walk-$f $f new ready --show marine2-walk --free --cam -1490.5,10.4,1534.2,-1490.5,10.2,1527.5
done
echo "== done $(date -u +%H:%M:%S)"
