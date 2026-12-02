#!/usr/bin/env bash
# The arena on two screens, one line each (findings/native-arena-view.md "How to start it"). The game draws the flight
# on the main monitor; the seat's YAML opens by itself on the second monitor (a window of the game: --arena-text).
#
#   native/tools/arena-view/arena.sh fly [seed] [entrant]     you fly E0; the YAML of your seat on monitor 2
#   native/tools/arena-view/arena.sh pilot [seed]             the scripted pilot flies it through the socket; you watch
#   native/tools/arena-view/arena.sh model [seed] [bot args]  the model flies it through the socket (arena-bot's
#                                                             bot.mjs: COSTS API CREDIT, its own ledger and caps)
#   native/tools/arena-view/arena.sh replay FILE              a record played back (Space, - =, Left Right, 0-9, V)
#
# In every mode the cameras are yours (V: chase / cockpit / in a replay the free camera; the hat or right mouse looks).
# The browser page of the same feed is at http://localhost:7370 while this runs (view.mjs).
# NGC_DEST=<folder> picks the game's folder under %USERPROFILE% (default NGC-1980-arena: never the main build's folder).
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
native="$(cd "$here/../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
# He starts this himself: no waiting for an idle keyboard (that wait keeps agents' picture runs out of his way).
export NGC_FORCE=1 JOBS="${JOBS:-4}"
# The game is built from this checkout into its own folder, never over the main build the desktop shortcut runs.
export NGC_DEST="${NGC_DEST:-NGC-1980-arena}"
mode="${1:-}"; shift || true
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done; }
trap cleanup EXIT
log="${TMPDIR:-/tmp}/ngc-arena-view.log"
# the feed's page and the seat's bridge (WSL cannot reach the game's localhost on Windows; the game dials in here)
node "$here/view.mjs" --seat-bridge > "$log" 2>&1 &
pids+=($!)
# (the agent may connect only once the bridge listens: wait for the page, which starts with it)
for _ in $(seq 50); do (exec 3<>/dev/tcp/127.0.0.1/7370) 2>/dev/null && break; sleep 0.2; done
game() { "$native/tools/win-run.sh" -- "$@"; }
case "$mode" in
  fly)
    game --arena e0 --seed "${1:-0}" --entrant "${2:-jayjay}"
    ;;
  pilot)
    (cd "$native" && cargo build --release -j "$JOBS" -p ngc-arena --example client) || exit 1
    # (it waits at the bridge until the game has started and dialled in)
    "$native/target/release/examples/client" --port 7360 --rate 30 > "${TMPDIR:-/tmp}/ngc-arena-pilot.log" 2>&1 &
    pids+=($!)
    game --arena e0 --arena-seat socket --seed "${1:-0}" --entrant scripted-pilot-e0 --entrant-kind anchor
    ;;
  model)
    seed="${1:-0}"; shift || true
    echo "arena: the model flies: this costs API credit (arena-bot's ledger and caps apply)."
    node "$native/tools/arena-bot/bot.mjs" --port 7360 --seed "$seed" "$@" &
    pids+=($!)
    game --arena e0 --arena-seat socket --seed "$seed" --entrant "model-s$seed" --entrant-kind verified_agent
    ;;
  replay)
    f="${1:?arena.sh replay FILE}"
    profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
    dest="$(wslpath -u "$profile")/$NGC_DEST"
    mkdir -p "$dest/recs"
    cp -f "$f" "$dest/recs/"
    [ -f "$f.result.json" ] && cp -f "$f.result.json" "$dest/recs/"
    game --arena-replay "recs\\$(basename "$f")"
    ;;
  *)
    sed -n 2,13p "${BASH_SOURCE[0]}"; exit 2 ;;
esac
