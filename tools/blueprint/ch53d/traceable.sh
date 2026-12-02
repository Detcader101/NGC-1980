#!/bin/bash
# traceable.sh: the Commons CC BY 3.0 CH-53D three-view (docs/ngc1980/reference/ch53d/, SVG) -> traceable4.png under
# native/tools/blueprint/src/ch53/ (gitignored: regenerated): rasterized at 4x on white (3524 x 1764), the rotor blades
# lying over the views and the top view's hub disc removed by element id (svgcut.mjs beside this script).
#   cd /home/jayjay/thrust-zarch/tools && CHROME_PATH=... bash <worktree>/tools/blueprint/ch53d/traceable.sh <worktree>
#   (svgcut.mjs resolves puppeteer-core from the cwd)
w=${1:-.}; r=$w/docs/ngc1980/reference/ch53d; d=$w/native/tools/blueprint/src/ch53; mkdir -p $d
node $w/tools/blueprint/ch53d/svgcut.mjs $r/commons-ch53d-three-view-jetijones-ccby3.svg $d/traceable4.png 4 \
  '[id^=g5793];#path11241;#path4118;#path3217-8;#path3217-8-8;[id^=path3869];#path3217-80;#path3217-80-3'
