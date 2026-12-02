#!/usr/bin/env bash
# soldier4: the program's pictures of the motion's second pass (findings docs/ngc1980/findings/native-soldier4.md, goal 7).
#   native/tools/soldier4-shots.sh LOGDIR [name ...]     every run below (or those named), one at a time
# Each run goes through win-run.sh (its lock, the idle keyboard, the user's games), lands in
# %USERPROFILE%\NGC-1980-soldier4 and writes its picture into its shots folder; its stdout goes to LOGDIR/<name>.log
# (read it for wgsl / naga / ERROR / Validation / panicked before believing the picture).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
logs="${1:?LOGDIR}"
shift
mkdir -p "$logs"
export NGC_DEST=NGC-1980-soldier4 NGC_IDLE_WAIT="${NGC_IDLE_WAIT:-7200}" JOBS="${JOBS:-4}"
export WSLENV="${WSLENV:+$WSLENV:}NGC_SOLDIER_BODY:NGC_SOLDIER_POSE"
profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
shots="$profile\\NGC-1980-soldier4\\shots"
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
    --shot "$shots\\$name.png" --priority high --frames "$frames" "$@" > "$logs/$name.log" 2>&1 < /dev/null
  local rc=$?
  [ $rc = 0 ] && built=1
  echo "   exit $rc; $(grep -ciE 'wgsl|naga|ERROR|Validation|panicked' "$logs/$name.log") suspicious lines"
}
# (in the order they matter: the line-up of the postures, the drill square from the side, the aim close, the levels)
# the line-up (old, then the new at the ready, aimed, kneeling, kneeling aimed, prone), from the front and the south-west
run s4-lineup-front 600 new ready --show marine2-lineup --free --cam -1493.3,10.6,1535.8,-1493.3,10.05,1530
run s4-lineup-side 600 new ready --show marine2-lineup --free --cam -1500.2,10.3,1533.0,-1493.6,9.95,1530
# the aim from close (the cheek, the hands round grip and handguard)
run s4-aim-close 600 new aim --show marine2 --free --cam -1490.2,10.75,1531.0,-1491.2,10.85,1530.1
# the drill (marine2-drill: 2.5 m west of the old figure, facing west), square from the south at 4 m: on the knee,
# aimed on the knee, going prone, prone, rising, walking off (frame counts at about 60 a second)
for f in 120 170 260 360 445 600; do
  run s4-drill-$f $f new ready --show marine2-drill --free --cam -1493.1,10.4,1534.0,-1493.1,10.0,1530
done
# the middle and far levels moving (the drill walking off): 30 m and 100 m south, the far one from 20 m up
run s4-drill-30m 600 new ready --show marine2-drill --free --cam -1493.1,11.0,1560,-1493.1,10.2,1530
run s4-drill-100m 600 new ready --show marine2-drill --free --cam -1493.1,30.0,1630,-1493.1,10.0,1530
echo "== done $(date -u +%H:%M:%S)"
