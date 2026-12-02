#!/usr/bin/env bash
# DAgger rounds (policy1): the newest learner flies a share of the flights, the teacher (synced to what was decided)
# labels every frame, the network is trained again on everything gathered so far, and a quick check is printed.
#   bash tools/arena-policy/dagger.sh FIRST LAST [FLIGHTS] [BETA]     (from native/; round N reads runs/m$((N-1)))
# Files: ~/.cache/ngc-policy1/data/d<N>.bin, ~/.cache/ngc-policy1/runs/m<N>.ngcpol (resume at any round).
set -euo pipefail
first=$1 last=$2 flights=${3:-800} beta=${4:-0.7}
C=~/.cache/ngc-policy1
P=./target/release/examples/policy
PY=$C/venv/bin/python
for ((n = first; n <= last; n++)); do
  prev=$C/runs/m$((n - 1)).ngcpol
  nice -n 10 $P gen $C/data/d$n.bin --flights "$flights" --noise 0.1 --learner "$prev" --beta "$beta" --threads 12 --seed0 $((n * 11))
  # shellcheck disable=SC2046
  nice -n 10 $PY tools/arena-policy/train.py $C/runs/m$n.ngcpol $(ls $C/data/d*.bin | sort -V) --epochs 30 --threads 8 \
    --note "dagger round $n" | tail -2
  nice -n 10 $P grid $C/runs/m$n.ngcpol --rates 30,5 --delays 0,200 --threads 12 | tail -7
done
