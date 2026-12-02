#!/bin/sh
# repro.sh: rebuild twice and check that the outputs are the same bytes (the guard for soldier.glb's determinism).
#   native/tools/soldier/repro.sh        exit 0 and the hashes when both builds agree, 1 otherwise
set -e
# (build.sh prints a Traceback line when a step fails: repro.sh fails on it too)
cd "$(dirname "$0")/../../.."
A=native/assets/soldier
out1=$(sh native/tools/soldier/build.sh 2>&1); echo "$out1" | grep -q Traceback && { echo "$out1"; exit 1; }
h1=$(sha256sum $A/soldier.glb $A/skeleton.json $A/readback.json)
out2=$(sh native/tools/soldier/build.sh 2>&1); echo "$out2" | grep -q Traceback && { echo "$out2"; exit 1; }
h2=$(sha256sum $A/soldier.glb $A/skeleton.json $A/readback.json)
echo "$h2"
if [ "$h1" = "$h2" ]; then echo "repro: the same bytes twice"; else echo "repro: DIFFERENT"; echo "$h1"; exit 1; fi
