#!/usr/bin/env bash
# soldier1: the program runs and pictures owed for the new on-foot controller (NGC_SOLDIER=new; findings
# docs/ngc1980/findings/native-soldier1.md, "The program's side"). NOT run by the agent that wrote it: the user was
# playing. Run it when the screen is free (win-run.sh waits for an idle keyboard and takes the picture lock).
#   native/tools/soldier1-owed.sh            every run below, one at a time
#   native/tools/soldier1-owed.sh walk-new   one run by name
# Each run lands in %USERPROFILE%\NGC-1980-soldier1 and writes its picture into its shots folder; the program's
# summary (stdout) carries the "foot: soldier (NGC_SOLDIER=new)" line with the frame cost and the eye's largest step.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
export NGC_DEST=NGC-1980-soldier1
# the environment the Windows program sees (WSL interop passes only what WSLENV names)
export WSLENV="${WSLENV:+$WSLENV:}NGC_SOLDIER:NGC_SOLDIER_SCRIPT:NGC_SOLDIER_LEAN"
profile="$(cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
shots="$profile\\NGC-1980-soldier1\\shots"
built=0
run() { # name, NGC_SOLDIER, script, frames, extra game arguments...
  local name="$1" mode="$2" script="$3" frames="$4"
  shift 4
  local nb=()
  [ "$built" = 1 ] && nb=(--no-build)
  built=1
  echo "== $name"
  NGC_SOLDIER="$mode" NGC_SOLDIER_SCRIPT="$script" "$here/win-run.sh" "${nb[@]}" -- \
    --foot --shot "$shots\\$name.png" --frames "$frames" "$@"
}
only="${1:-}"

# the same walk on HOME ISLAND, new against old: 2 s still, 3 s forward at a run, a stop, 1 s, 2 s at a walk
# (--autowalk starts both on the nearest road facing along it and drives the old Marine; the new one walks its script)
[ -z "$only" -o "$only" = walk-new ] && run walk-new new "2:fwd,5:stop,6:walk,6.1:fwd,8:stop" 600 --autowalk
[ -z "$only" -o "$only" = walk-old ] && run walk-old old "" 600 --autowalk
# first person: standing, crouched, prone, leaning each way, aimed (a picture at the end of each)
[ -z "$only" -o "$only" = stand ] && run stand new "" 240
[ -z "$only" -o "$only" = crouch ] && run crouch new "1:crouch" 240
[ -z "$only" -o "$only" = prone ] && run prone new "1:prone" 300
[ -z "$only" -o "$only" = lean-left ] && run lean-left new "1:lean_l" 240
[ -z "$only" -o "$only" = lean-right ] && run lean-right new "1:lean_r" 240
[ -z "$only" -o "$only" = aimed ] && run aimed new "1:aim" 240
[ -z "$only" -o "$only" = aimed-lean ] && run aimed-lean new "1:aim,1.5:lean_r" 240
[ -z "$only" -o "$only" = prone-lean ] && run prone-lean new "1:prone,2.5:lean_l,2.6:aim" 360
# a vault: no wall of known height stands in front of the start, so the run walks forward pressing the vault key every
# second (NoVault where there is no edge); a built 0.6 / 1.0 m wall for this picture is job 6's.
[ -z "$only" -o "$only" = vault ] && run vault new "1:fwd,2:vault,3:vault,4:vault,5:vault,6:vault,7:stop" 540
# a sprint and its stop (the summary's end position against the trace's numbers)
[ -z "$only" -o "$only" = sprint ] && run sprint new "1:fwd,1.1:sprint,4:stop" 360
exit 0
