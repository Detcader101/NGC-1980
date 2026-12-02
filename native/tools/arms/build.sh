#!/bin/sh
# Rebuild native/assets/arms/ from the sources (one Blender process at a time, lowest priority).
#   native/tools/arms/build.sh       trace, textures, rifle, export, read-back, fit
# The traced photograph is committed (docs/ngc1980/reference/m14/); every step is seeded, so a rebuild repeats.
set -e
cd "$(dirname "$0")/../../.."
export PYTHONHASHSEED=0
BPY="nice -n 19 $HOME/.local/share/ngc1980/blender-python"
B=native/tools/blueprint/src/arms/build
for s in trace textures rifle export; do
  echo "== $s"; $BPY native/tools/arms/$s.py 2>&1 | grep -E "Error|Traceback|^(trace|textures|rifle|exported)" || true
done
node native/tools/arms/glbread.mjs native/assets/arms/m21.glb --json native/assets/arms/readback.json > /dev/null
echo "read back: native/assets/arms/readback.json"
# the side fit against the trace (the telescope, mount, sling and magazine hidden: the photographed rifle has none)
$BPY native/tools/arms/render.py $B/rifle.blend $B/fit fit_side mask=1 \
  hide=lod0_scope+lod0_power_ring+lod0_cam+lod0_cap+lod0_lens+lod0_sling+lod0_magazine+lod0_mount 2>&1 | grep -E "Error|Traceback" || true
$BPY native/tools/arms/fit.py $B/fit/fit_side.png --json native/assets/arms/fit.json --overlay $B/fit/overlay.png 2>&1 | grep "{"
