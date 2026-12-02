#!/bin/sh
# Rebuild native/assets/soldier/ from the sources (one process at a time, lowest priority).
#   native/tools/soldier/build.sh            fetch (if missing), body, textures, garments, kit, poses, export, read-back,
#                                            motion (soldier2: needs the motion sources, motion_sources.json)
set -e
cd "$(dirname "$0")/../../.."
# PYTHONHASHSEED fixed: Python orders sets of strings by a per-process random hash, and some steps iterate such sets
# (bone names): with it fixed, two rebuilds give the same bytes (repro.sh)
export PYTHONHASHSEED=0
BPY="nice -n 19 $HOME/.local/share/ngc1980/blender-python"
$HOME/.local/bin/python3.11 -I native/tools/soldier/fetch.py
for s in body textures garments kit poses export; do
  echo "== $s"; $BPY native/tools/soldier/$s.py 2>&1 | grep -E "Error|Traceback|^(height|body|garments|kit|poses|exported)" || true
done
node native/tools/soldier/glbread.mjs native/assets/soldier/soldier.glb --json native/assets/soldier/readback.json > /dev/null
echo "read back: native/assets/soldier/readback.json"
# soldier2: the motion and the poses for the crate (soldier.skel, soldier.clips, clips.json), from the GLB above
echo "== motion"; $BPY native/tools/soldier/motion.py 2>&1 | grep -E "Error|Traceback|^motion|aim:" || true
# soldier2: the textures as WebP for the program (soldier.tex)
echo "== progtex"; $BPY native/tools/soldier/progtex.py 2>&1 | grep -E "Error|Traceback|soldier.tex" || true
