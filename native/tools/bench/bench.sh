#!/usr/bin/env bash
# The program's frame-time benchmark: every view of views.tsv run back to back on the Windows desktop with the
# release build that is already built (it does not build, and it runs the one build it copied at its first view to
# the end, whatever is built meanwhile), each view's frame times read from the report the
# program writes beside its picture.
#
#   native/tools/bench/bench.sh [label]            every view once
#   REPS=3 native/tools/bench/bench.sh [label]     every view three times: the table shows the best median of the
#                                                  three and the worst p99 (other builds on the PC only ever add time)
#   VIEWS="liftoff jeep" native/tools/bench/bench.sh   only those views
#   NGC_BENCH_ENV="NGC_FLORA=0" ...                environment for the program (an A/B switch), passed through WSLENV
#
# Output: a Markdown table on stdout and in $OUT (default: a file under the scratch folder given as BENCH_TMP, or
# /tmp). Pictures and reports land in %USERPROFILE%\NGC-1980-native-bench\shots (never the folder the desktop
# shortcut runs). It waits, as every picture run does, until nobody has touched keyboard or mouse for 90 s and never
# opens over a running game; a view that cannot be taken in its wait is marked "-".
set -u
here="$(cd "$(dirname "$0")/.." && pwd)"   # native/tools
label="${1:-$(cd "$here" && git rev-parse --short HEAD 2>/dev/null)}"
reps="${REPS:-1}"
tmp="${BENCH_TMP:-/tmp}"
out="${OUT:-$tmp/bench-$label.md}"
dest="NGC-1980-native-bench"
profile="$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')"
shots="$(wslpath -u "$profile")/$dest/shots"
envs="${NGC_BENCH_ENV:-}"
names=""
for kv in $envs; do export "$kv"; names="${names:+$names:}${kv%%=*}"; done
[ -n "$names" ] && export WSLENV="${WSLENV:+$WSLENV:}$names"

{
  echo "### Benchmark \`$label\` ($(date -u +'%Y-%m-%d %H:%M UTC'); $reps run(s) a view${envs:+; $envs})"
  echo
  echo "| View | Kind | median ms | mean ms | p99 ms | max ms | fps (median) | load |"
  echo "|---|---|---|---|---|---|---|---|"
} > "$out"

keep=0
# The program in Windows' HIGH priority class (BENCH_PRIORITY=normal for none): builds running in WSL otherwise
# take the cores a frame needs, and every time came out two to three times too long.
prio="--priority high"
[ "${BENCH_PRIORITY:-high}" = high ] || prio=""
while IFS=$'\t' read -r name kind args; do
  case "$name" in ''|\#*) continue ;; esac
  if [ -n "${VIEWS:-}" ] && ! grep -qw -- "$name" <<<"$VIEWS"; then continue; fi
  best_med=""; best_mean=""; worst_p99=""; worst_max=""; loads=""
  for r in $(seq 1 "$reps"); do
    rc=1
    for try in 1 2 3 4 5 6 7 8 9 10 11 12; do
      # shellcheck disable=SC2086
      NGC_KEEP="$keep" NGC_DEST="$dest" NGC_IDLE_WAIT="${NGC_IDLE_WAIT:-1800}" bash "$here/win-run.sh" --no-build -- \
        --shot "$profile\\$dest\\shots\\bench-$name.png" $prio $args > "$tmp/bench-$name.log" 2>&1 < /dev/null
      # (< /dev/null: the program would read the rest of views.tsv from this loop's standard input)
      rc=$?
      # (the first run that started the program has copied the build: the rest run that file)
      [ $rc -eq 0 ] && keep=1
      [ $rc -eq 0 ] && break
      sleep 40
    done
    [ $rc -eq 0 ] || continue
    line="$(grep -a -m1 '^frame ms:' "$shots/bench-$name.png.txt" 2>/dev/null)"
    [ -n "$line" ] || continue
    read -r mean med p99 max <<<"$(sed -E 's/.*avg ([0-9.]+) +median ([0-9.]+) +p99 ([0-9.]+) +max ([0-9.]+).*/\1 \2 \3 \4/' <<<"$line")"
    load="$(cut -d' ' -f1 /proc/loadavg)"
    loads="${loads:+$loads / }$load"
    if [ -z "$best_med" ] || awk "BEGIN{exit !($med < $best_med)}"; then best_med="$med"; best_mean="$mean"; fi
    if [ -z "$worst_p99" ] || awk "BEGIN{exit !($p99 > $worst_p99)}"; then worst_p99="$p99"; fi
    if [ -z "$worst_max" ] || awk "BEGIN{exit !($max > $worst_max)}"; then worst_max="$max"; fi
  done
  if [ -n "$best_med" ]; then
    fps="$(awk "BEGIN{printf \"%.0f\", 1000/$best_med}")"
    echo "| $name | $kind | $best_med | $best_mean | $worst_p99 | $worst_max | $fps | $loads |" >> "$out"
  else
    echo "| $name | $kind | - | - | - | - | - | not taken |" >> "$out"
  fi
done < "$here/bench/views.tsv"

{
  echo
  if [ -n "$prio" ]; then
    echo "The load column is the Linux side's one-minute load average at each run (other builds on the PC). The program ran in the HIGH priority class of Windows, which keeps those builds from taking its cores."
  else
    echo "The load column is the Linux side's one-minute load average at each run: at normal priority, with a load above about 2, another build was running and the times are too high."
  fi
} >> "$out"
cat "$out"
