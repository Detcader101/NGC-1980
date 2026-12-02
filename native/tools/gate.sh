#!/usr/bin/env bash
# The gate a build passes before it becomes the program Jay Jay's shortcut runs (kept in the repository since
# 2026-11-23: the scratchpad copies went with a reboot).
#   native/tools/gate.sh [--no-build] [--no-deploy] [list file] [out dir]
# 1. builds the program for Windows (release) and strips it to a candidate file;
# 2. copies the candidate once into %USERPROFILE%\NGC-1980-native-test and runs every line of the list from that
#    one file (NGC_KEEP=1), one window at a time through win-run.sh (which queues on the picture lock and waits for
#    an idle keyboard), each with a picture and a frame count;
# 3. a run passes when the program exits 0, its log has no line with wgsl, naga, ERROR, Validation or panicked,
#    its picture exists, and the tested file is still the candidate (cmp);
# 4. if every run passed and no game of his is running, copies the candidate to %USERPROFILE%\NGC-1980-native.
# It also waits while one of NGC_HOLD_PROCS (a tasklist pattern, default the games he has asked not to be disturbed
# in) is running, so that a session of his pauses the gate instead of sharing the screen and the processor with it.
# List lines: name|ENV=value ENV2=value|game arguments      (# starts a comment; the env part may be empty)
set -u
export PATH="$HOME/.cargo/bin:$PATH"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
build=1; deploy=1
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) build=0; shift ;;
    --no-deploy) deploy=0; shift ;;
    *) break ;;
  esac
done
list="${1:-$here/tools/gate.list}"
out="${2:-$here/target/gate}"
hold="${NGC_HOLD_PROCS:-Marvel-Win64-Shipping|TEKKEN|Polaris-Win64-Shipping}"
mkdir -p "$out"
sum="$out/summary.txt"
: > "$sum"
say() { echo "$*" | tee -a "$sum"; }
held() { /mnt/c/Windows/System32/tasklist.exe 2>/dev/null < /dev/null | grep -qiE "$hold"; }
wait_free() { while held; do sleep 30; done; }
flying() { /mnt/c/Windows/System32/tasklist.exe /FI "IMAGENAME eq ngc1980.exe" 2>/dev/null < /dev/null | grep -qi '^ngc1980.exe'; }

cd "$here" || exit 9
# NGC_FORCE=1 (only on his word): the runs do not wait for an idle keyboard, and the gate holds the picture lock for
# all of its runs so that other queued runs, which wait for the keyboard while holding it, cannot stand in its way.
if [ "${NGC_FORCE:-0}" = 1 ]; then
  exec 9> /tmp/ngc1980-win-run.lock
  flock -w "${NGC_LOCK_WAIT:-900}" 9 || { say "gate: could not get the picture lock"; exit 3; }
  export NGC_LOCK_HELD=1
  say "gate: FORCED (no wait for the keyboard); the picture lock is held for the whole gate"
fi
commit="$(git rev-parse --short HEAD)$(git diff --quiet HEAD -- . 2>/dev/null || echo +)"
exe="$here/target/x86_64-pc-windows-gnu/release/ngc1980.exe"
cand="$here/target/ngc1980-candidate.exe"
if [ "$build" = 1 ]; then
  wait_free
  say "gate: building $commit ($(date -u +%H:%M) UTC)"
  if ! NGC_COMMIT="$commit" nice -n 10 cargo build -j "${JOBS:-8}" -p ngc-app --release --target x86_64-pc-windows-gnu > "$out/build.log" 2>&1; then
    say "gate: BUILD FAILED (see $out/build.log)"; tail -5 "$out/build.log" | tee -a "$sum"; exit 2
  fi
fi
[ -f "$exe" ] || { say "gate: $exe is missing"; exit 2; }
x86_64-w64-mingw32-strip -o "$cand" "$exe" || { say "gate: strip failed"; exit 2; }
profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
win="$(wslpath -u "$profile")"
test_dir="$win/NGC-1980-native-test"
mkdir -p "$test_dir/shots"
cp -f "$cand" "$test_dir/ngc1980.exe" || { say "gate: cannot copy the candidate into the test folder"; exit 2; }
say "gate: candidate $commit, $(stat -c %s "$cand") bytes; runs from $profile\\NGC-1980-native-test"

pass=0; fail=0; failed=""
while IFS='|' read -r name env args <&3; do
  case "$name" in ''|'#'*) continue ;; esac
  wait_free
  log="$out/$name.log"
  shot="$profile\\NGC-1980-native-test\\shots\\$name.png"
  rm -f "$test_dir/shots/$name.png"
  # (WSL interop passes to the Windows program only the variables WSLENV names)
  names="$(echo "$env" | tr ' ' '\n' | sed -n 's/=.*//p' | paste -sd: -)"
  # shellcheck disable=SC2086
  env WSLENV="${WSLENV:+$WSLENV:}$names" $env NGC_DEST=NGC-1980-native-test NGC_KEEP=1 \
    NGC_IDLE_WAIT="${NGC_IDLE_WAIT:-7200}" NGC_LOCK_WAIT="${NGC_LOCK_WAIT:-7200}" \
    timeout 9000 bash "$here/tools/win-run.sh" --no-build -- --shot "$shot" --priority high $args \
    > "$log" 2>&1 < /dev/null
  rc=$?
  bad="$(grep -ciE 'wgsl|naga|ERROR|Validation|panicked' "$log")"
  pic=no; [ -s "$test_dir/shots/$name.png" ] && pic=yes
  same=no; cmp -s "$cand" "$test_dir/ngc1980.exe" && same=yes
  ms="$(grep -oE 'frame ms: avg [0-9.]+ +median [0-9.]+ +p99 [0-9.]+' "$log" | tail -1)"
  if [ "$rc" = 0 ] && [ "$bad" = 0 ] && [ "$pic" = yes ] && [ "$same" = yes ]; then
    pass=$((pass + 1)); say "PASS $name  ${ms:-}"
  else
    fail=$((fail + 1)); failed="$failed $name"
    say "FAIL $name  rc=$rc bad-lines=$bad picture=$pic same-file=$same  ${ms:-}"
    grep -iE 'wgsl|naga|ERROR|Validation|panicked|win-run:' "$log" | head -4 | tee -a "$sum"
  fi
done 3< "$list"
say "gate: $pass passed, $fail failed${failed:+:$failed} ($(date -u +%H:%M) UTC)"
want="$(grep -cvE '^(#|$)' "$list")"
if [ "$fail" != 0 ]; then exit 1; fi
if [ "$pass" != "$want" ]; then say "gate: only $pass of the list's $want runs ran: NOT deployed"; exit 1; fi
if [ "$deploy" != 1 ]; then say "gate: not deployed (--no-deploy)"; exit 0; fi
if flying; then say "gate: all passed, but ngc1980.exe is running: NOT deployed (run with --no-build again when it is closed)"; exit 3; fi
mkdir -p "$win/NGC-1980-native"
[ -f "$win/NGC-1980-native/ngc1980.exe" ] && cp -f "$win/NGC-1980-native/ngc1980.exe" "$win/NGC-1980-native/ngc1980-previous.exe"
cp -f "$cand" "$win/NGC-1980-native/ngc1980.exe" && say "gate: DEPLOYED $commit to $profile\\NGC-1980-native\\ngc1980.exe ($(date -u +%H:%M) UTC)"
