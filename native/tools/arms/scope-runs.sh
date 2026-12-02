#!/usr/bin/env bash
# arms1: the telescope's picture in the program (scope.rs, --scope-test), in three places, one window at a time.
#   native/tools/arms/scope-runs.sh [open|village|war ...]     (default: all three; build first: win-run.sh builds)
# Each run lands in %USERPROFILE%\NGC-1980-arms; its pictures (scope-<place>-<step>.png) and frame times
# (scope-<place>.txt) are written into its shots folder; the log here beside them. win-run.sh queues on the picture
# lock and waits for an idle keyboard and for the user's games to be closed.
set -u
here="$(cd "$(dirname "$0")/.." && pwd)"
export NGC_DEST=NGC-1980-arms
profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
shots="$profile\\NGC-1980-arms\\shots"
out="$(wslpath -u "$profile")/NGC-1980-arms/shots"
places=("$@"); [ ${#places[@]} -eq 0 ] && places=(open village war)
for p in "${places[@]}"; do
  extra=(); [ "$p" = war ] && extra=(--war 4)
  echo "== $p"
  "$here/win-run.sh" --no-build -- --free "${extra[@]}" --scope-test "$p" --shot "$shots\\scope-$p-end.png" --frames 4000 \
    < /dev/null > "/tmp/arms1-scope-$p.log" 2>&1
  echo "exit $?"
  mkdir -p "$out"; cp "/tmp/arms1-scope-$p.log" "$out/" 2>/dev/null
  grep -iE "wgsl|naga|ERROR|Validation|panicked" "/tmp/arms1-scope-$p.log" | head -20
done
