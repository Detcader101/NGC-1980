#!/bin/sh
# Render the evidence sheets (Cycles, CPU, 4 threads, low samples, one process at a time) into
# docs/ngc1980/evidence/native-soldier-body/. Needs build/ from build.sh.
set -e
cd "$(dirname "$0")/../../.."
BPY="nice -n 19 $HOME/.local/share/ngc1980/blender-python"
B=native/tools/blueprint/src/soldier-body/build; G=native/assets/soldier/soldier.glb
T=$B/renders; E=docs/ngc1980/evidence/native-soldier-body; mkdir -p $T $E
R() { $BPY native/tools/soldier/render.py "$@" 2>&1 | grep -E "Error|Traceback" || true; }
C() { $BPY native/tools/soldier/compose.py "$@" 2>&1 | grep -E "Error|Traceback|composed" || true; }
R $B/posed.blend $T/stand front,q3,side,back w=600 h=800 spp=20 pose=stand
C $E/01-turnaround-3m.png 4 800 $T/stand/front.png $T/stand/q3.png $T/stand/side.png $T/stand/back.png
R $B/posed.blend $T/close head:0.7:20:1.70:1.66:60,hands:0.8:35:1.0:0.88:55,kit:1.25:25:1.25:1.15:50,feet w=700 h=700 spp=24 pose=stand
C $E/02-close-head-hands-kit-boots.png 4 700 $T/close/head.png $T/close/hands.png $T/close/kit.png $T/close/feet.png
for p in stress_arms_overhead stress_deep_crouch; do R $B/posed.blend $T/$p q3 w=600 h=800 spp=16 pose=$p; done
R $B/posed.blend $T/stress_rifle_shouldered q3 w=600 h=800 spp=16 pose=stress_rifle_shouldered show=rifle_standin
R $B/posed.blend $T/stress_prone_elbows pr:2.8:60:1.1:0.25:40:0.8 w=800 h=800 spp=16 pose=stress_prone_elbows
C $E/03-stress-poses.png 4 800 $T/stress_arms_overhead/q3.png $T/stress_deep_crouch/q3.png $T/stress_prone_elbows/pr.png $T/stress_rifle_shouldered/q3.png
R $B/posed.blend $T/stress_arms_overhead sh:1.3:150:1.6:1.55:45 w=600 h=600 spp=16 pose=stress_arms_overhead
R $B/posed.blend $T/stress_deep_crouch kn:1.2:60:0.7:0.45:45 w=600 h=600 spp=16 pose=stress_deep_crouch
R $B/posed.blend $T/stress_rifle_shouldered hd:0.9:60:1.55:1.4:45 w=600 h=600 spp=16 pose=stress_rifle_shouldered show=rifle_standin
R $B/posed.blend $T/stress_prone_elbows el:1.3:20:0.6:0.3:45:1.2 w=600 h=600 spp=16 pose=stress_prone_elbows
C $E/04-stress-closeups.png 4 600 $T/stress_arms_overhead/sh.png $T/stress_deep_crouch/kn.png $T/stress_prone_elbows/el.png $T/stress_rifle_shouldered/hd.png
# the three levels, each at the distance it is meant for, at 1080p and 70 degrees vertical (lens 25.7 mm on 36 mm)
for l in lod0_:12 soldier_lod1:50 soldier_lod2:150; do n=${l%%:*}; d=${l##*:}
  R $G $T/lod_$n v:$d:30:1.6:0.9:25.7 w=1920 h=1080 spp=16 only=$n pose=stand ; done
C $E/06-lods-at-their-distances-1080p.png 3 540 $T/lod_lod0_/v.png $T/lod_soldier_lod1/v.png $T/lod_soldier_lod2/v.png $T/lod_lod0_/v.png@900,460,1020,620 $T/lod_soldier_lod1/v.png@945,500,975,560 $T/lod_soldier_lod2/v.png@952,525,968,548
for n in lod0_ soldier_lod1 soldier_lod2; do R $G $T/lodc_$n q3 w=500 h=650 spp=12 only=$n pose=stand; done
C $E/07-lods-close-3m.png 3 650 $T/lodc_lod0_/q3.png $T/lodc_soldier_lod1/q3.png $T/lodc_soldier_lod2/q3.png
# proportions: flat silhouettes of the bare body (body.blend), orthographic, 2 m frame
R $B/body.blend $T/masks mask_front,mask_side w=800 h=800
C $E/05-proportions-masks.png 2 800 $T/masks/mask_front.png $T/masks/mask_side.png
# the old figure (people-01, the game's window) and the new render with the same framing: 3 m, ~58 deg vertical
R $B/posed.blend $T/old_new frame:3.0:0:1.6:1.02:17.4 w=1920 h=1080 spp=20 pose=stand
C $E/08-old-vs-new-same-size.png 2 620 docs/ngc1980/evidence/native-app-people/people-01-marine-3m.png@760,380,1160,1000 $T/old_new/frame.png@760,250,1160,870
# the 10 June 1980 photograph (public domain) beside a render of the same items
R $B/posed.blend $T/photo ph:1.5:-25:1.35:1.2:45 w=700 h=700 spp=20 pose=stand
C $E/09-photo-1980-vs-render.png 2 700 docs/ngc1980/reference/soldier-body/usmc-tbs-1980-06-10.jpg@430,0,1020,691 $T/photo/ph.png
# second pass: the first attempt's pictures (commit 7956306e) beside this pass's, same framing: head, kit, boots, back
O=$T/first; mkdir -p $O
for f in 01-turnaround-3m.png 02-close-head-hands-kit-boots.png 04-stress-closeups.png; do git show 7956306e:$E/$f > $O/$f; done
C $E/10-first-vs-second-pass.png 4 600 $O/02-close-head-hands-kit-boots.png@0,0,700,700 $E/02-close-head-hands-kit-boots.png@0,0,700,700 $O/02-close-head-hands-kit-boots.png@1412,0,2112,700 $E/02-close-head-hands-kit-boots.png@1412,0,2112,700 $O/02-close-head-hands-kit-boots.png@2118,0,2818,700 $E/02-close-head-hands-kit-boots.png@2118,0,2818,700 $O/01-turnaround-3m.png@1818,0,2418,800 $E/01-turnaround-3m.png@1818,0,2418,800
