#!/usr/bin/env bash
# Build the game for Windows, copy it to the Windows side and run it there (WSL interop), so it draws on the real GPU.
#   native/tools/win-run.sh [--no-build] [--] [game arguments]
#   native/tools/win-run.sh -- --shot 'C:\Users\<you>\NGC-1980-native\shots\a.png' --frames 600
# The program lands in %USERPROFILE%\NGC-1980-native\ngc1980.exe. JOBS=<n> caps the build (default 8).
# NGC_DEST=<folder name> lands it in %USERPROFILE%\<folder name> instead: an agent working on the program takes its
# pictures from its own copy, so that the file Jay Jay's desktop shortcut runs is only ever the orchestrator's build.
# It waits for Jay Jay to be away from the keyboard before it opens the window (see below; exit 4 if he never is).
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
build=1
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) build=0; shift ;;
    --) shift; break ;;
    *) break ;;
  esac
done
if [ "$build" = 1 ]; then
  # (the report beside a picture names the commit it was built from; "+" when the tree had changes)
  commit="$(cd "$here" && git rev-parse --short HEAD 2>/dev/null)$(cd "$here" && git diff --quiet HEAD -- . 2>/dev/null || echo +)"
  (cd "$here" && NGC_COMMIT="$commit" cargo build -j "${JOBS:-8}" -p ngc-app --release --target x86_64-pc-windows-gnu)
fi
exe="$here/target/x86_64-pc-windows-gnu/release/ngc1980.exe"
[ -f "$exe" ] || { echo "win-run: $exe is missing (build first)" >&2; exit 1; }
# One window at a time. Several agents take pictures on this one screen: each waited for an idle keyboard and then
# all started together (2026-11-14: three full-screen windows at once, every frame time of theirs worthless). A
# run now queues on a lock, which the program inherits and holds until it exits. NGC_LOCK_WAIT seconds at most
# (default 1800), then exit 3 as for a running game.
# (NGC_LOCK_HELD=1: the caller holds the lock for a whole series of runs, as the gate does when it is forced)
[ "${NGC_LOCK_HELD:-0}" = 1 ] || exec 9> /tmp/ngc1980-win-run.lock
if [ "${NGC_LOCK_HELD:-0}" != 1 ] && ! flock -w "${NGC_LOCK_WAIT:-1800}" 9; then
  echo "win-run: other picture runs have held the screen for ${NGC_LOCK_WAIT:-1800} s: not started. Run again later." >&2
  exit 3
fi
# Never on top of a flight: if the game is already running (Jay Jay is in it), starting another copy would take
# the window focus from it, and with the focus its stick, throttle and pedals. The build above still happened.
running() {
  /mnt/c/Windows/System32/tasklist.exe /FI "IMAGENAME eq ngc1980.exe" 2>/dev/null | grep -qi '^ngc1980.exe'
}
if running; then
  echo "win-run: ngc1980.exe is running (someone is flying): not deployed, not started. Run again when it is closed." >&2
  exit 3
fi
# Never while he is at the keyboard or in a game: the window takes the focus, and with it whatever he types or plays.
# Wait until there has been no key or mouse input for NGC_IDLE_MIN seconds (default 90), for at most NGC_IDLE_WAIT
# seconds (default 900); give up with exit 4 after that. NGC_FORCE=1 skips the wait (only when he has said to).
hold="${NGC_HOLD_PROCS:-Marvel-Win64-Shipping|TEKKEN|Polaris-Win64-Shipping}"
gaming() { /mnt/c/Windows/System32/tasklist.exe 2>/dev/null | grep -qiE "$hold"; }
if [ "${NGC_FORCE:-0}" != 1 ]; then
  need="${NGC_IDLE_MIN:-90}"; left="${NGC_IDLE_WAIT:-900}"
  while :; do
    idle="$("$here/tools/win-idle.sh")"
    # (2026-11-23: nor while one of the games he has asked not to be disturbed in is running, whatever the keyboard says)
    [ "$idle" -ge "$need" ] && ! gaming && break
    if [ "$left" -le 0 ]; then
      echo "win-run: Jay Jay is at the keyboard or in a game (last input $idle s ago): no window opened. Run again later." >&2
      exit 4
    fi
    sleep 15; left=$((left - 15))
  done
  # (he may have started the game during that wait, or a run without the lock may have begun)
  if running; then
    echo "win-run: ngc1980.exe started while this run waited: not deployed, not started. Run again when it is closed." >&2
    exit 3
  fi
fi
profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
dest="$(wslpath -u "$profile")/${NGC_DEST:-NGC-1980-native}"
mkdir -p "$dest/shots"
# NGC_KEEP=1 runs the file the folder already holds (a benchmark copies its build once and then runs that one
# build to the end, whatever is built meanwhile).
if [ "${NGC_KEEP:-0}" != 1 ] || [ ! -f "$dest/ngc1980.exe" ]; then
  # Strip on the Linux side, then copy: the release profile keeps line tables (700 MB unstripped, 110 MB stripped),
  # and the Windows drive has been found full (2026-11-13: stripping in place failed there with an I/O error).
  stripped="$here/target/ngc1980-stripped.exe"
  # (only when the build is newer than the last strip, and only when the folder does not hold that file already: a
  # benchmark runs the same build fifteen times)
  if [ ! -f "$stripped" ] || [ "$exe" -nt "$stripped" ]; then
    x86_64-w64-mingw32-strip -o "$stripped" "$exe"
  fi
  cmp -s "$stripped" "$dest/ngc1980.exe" || cp -f "$stripped" "$dest/ngc1980.exe"
fi
echo "win-run: $profile\\${NGC_DEST:-NGC-1980-native}\\ngc1980.exe $*"
cd "$dest" && exec ./ngc1980.exe "$@"
