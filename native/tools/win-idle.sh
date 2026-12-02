#!/usr/bin/env bash
# Seconds since the last key or mouse input on the Windows side (GetLastInputInfo, through tools/win-idle.ps1).
# Used by win-run.sh: a game window opened while Jay Jay is at the keyboard takes his typing, and one opened while he
# is in a game takes the game's focus (2026-11-13: the letters of a message he was typing flew the Huey).
# Prints a whole number of seconds; prints 999999 if it cannot ask (then the caller's own rule decides).
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="$(cd /mnt/c && /mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$(wslpath -w "$here/win-idle.ps1")" 2>/dev/null | tr -d '\r' | tail -1)"
case "$out" in
  ''|*[!0-9]*) echo 999999 ;;
  *) echo "$out" ;;
esac
