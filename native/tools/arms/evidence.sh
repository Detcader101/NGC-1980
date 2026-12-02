#!/bin/sh
# The rifle's fault-finding sheets (Cycles on the CPU, 4 threads, low samples, one Blender process at a time) into
# docs/ngc1980/evidence/native-arms/. Needs build/ from build.sh.
set -e
cd "$(dirname "$0")/../../.."
BPY="nice -n 19 $HOME/.local/share/ngc1980/blender-python"
B=native/tools/blueprint/src/arms/build; G=native/assets/arms/m21.glb; T=$B/renders; E=docs/ngc1980/evidence/native-arms
mkdir -p $T $E
R() { $BPY native/tools/arms/render.py "$@" 2>&1 | grep -E "Error|Traceback" || true; }
C() { $BPY native/tools/arms/compose.py "$@" 2>&1 | grep -E "Error|Traceback|composed" || true; }
OPEN="cap_rear:105+cap_front:105"
# 01 turnaround at ~1.6 m: right, front-left three-quarter, left, from above, from behind the left shoulder
R $B/rifle.blend $T/turn right:1.7:0:4:0.56:-0.02:40,fl:1.6:-140:18:0.56:-0.02:40,left:1.7:180:4:0.56:-0.02:40,top:1.6:0:88:0.56:0.0:40,rear:1.1:120:22:0.50:0.03:40 w=900 h=520 spp=20 pose=$OPEN
C $E/01-turnaround.png 3 520 $T/turn/right.png $T/turn/fl.png $T/turn/left.png $T/turn/top.png $T/turn/rear.png
# 02 close: the receiver's heel and its markings, the telescope and the mount, the muzzle, the butt plate, the magazine
R $B/rifle.blend $T/heel heel:0.22:95:55:0.33:0.01:50 w=700 h=520 spp=24 hide=lod0_scope+lod0_mount+lod0_power_ring+lod0_cam+lod0_cap+lod0_lens
R $B/rifle.blend $T/close mount:0.42:200:12:0.44:0.04:50,muzzle:0.32:-45:12:1.07:0.0:50,butt:0.42:150:8:0.02:-0.09:50,mag:0.40:-20:-12:0.45:-0.08:50 w=700 h=520 spp=24 pose=$OPEN
C $E/02-close.png 3 520 $T/heel/heel.png $T/close/mount.png $T/close/muzzle.png $T/close/butt.png $T/close/mag.png
# 03 every moving part at both ends of its travel (left: rest, right: the other end)
V=bolt:0.36:20:30:0.44:0.0:50
R $B/rifle.blend $T/mv_bolt0 $V w=480 h=360 spp=16 hide=lod0_scope+lod0_mount+lod0_power_ring+lod0_cam+lod0_cap+lod0_lens
R $B/rifle.blend $T/mv_bolt1 $V w=480 h=360 spp=16 hide=lod0_scope+lod0_mount+lod0_power_ring+lod0_cam+lod0_cap+lod0_lens pose=bolt:0.098+op_rod:0.098
V=trig:0.22:-10:-8:0.37:-0.06:50
R $B/rifle.blend $T/mv_trig0 $V w=480 h=360 spp=16 hide=lod0_sling
R $B/rifle.blend $T/mv_trig1 $V w=480 h=360 spp=16 hide=lod0_sling pose=trigger:9+safety:14
V=mag:0.6:-15:-5:0.45:-0.08:40
R $B/rifle.blend $T/mv_mag0 $V w=480 h=360 spp=16 hide=lod0_sling
R $B/rifle.blend $T/mv_mag1 $V w=480 h=360 spp=16 hide=lod0_sling pose=magazine:0.10+mag_release:10
V=ap:0.20:160:15:0.38:0.025:60
R $B/rifle.blend $T/mv_ap0 $V w=480 h=360 spp=16 hide=lod0_scope+lod0_mount+lod0_power_ring+lod0_cam+lod0_cap+lod0_lens
R $B/rifle.blend $T/mv_ap1 $V w=480 h=360 spp=16 hide=lod0_scope+lod0_mount+lod0_power_ring+lod0_cam+lod0_cap+lod0_lens pose=rear_aperture:0.008+rear_elev_knob:360
V=caps:0.55:150:20:0.47:0.06:45
R $B/rifle.blend $T/mv_cap0 $V w=480 h=360 spp=16
R $B/rifle.blend $T/mv_cap1 $V w=480 h=360 spp=16 pose=$OPEN+power_ring:150+cam:150+scope:0.58+cap_elev:180
V=sling:1.6:0:4:0.55:-0.1:40
R $B/rifle.blend $T/mv_sl0 $V w=480 h=360 spp=16
R $B/rifle.blend $T/mv_sl1 $V w=480 h=360 spp=16 pose=sling:1
C $E/03-moving-parts.png 4 360 $T/mv_bolt0/bolt.png $T/mv_bolt1/bolt.png $T/mv_trig0/trig.png $T/mv_trig1/trig.png $T/mv_mag0/mag.png $T/mv_mag1/mag.png $T/mv_ap0/ap.png $T/mv_ap1/ap.png $T/mv_cap0/caps.png $T/mv_cap1/caps.png $T/mv_sl0/sling.png $T/mv_sl1/sling.png
# 04 the three levels each at the distance it is meant for, 1080p, 70 deg vertical (lens 25.7 mm on 36 mm): near at
# 0.8 m (a soldier's own rifle seen past him), middle at 15 m, far at 100 m; and enlarged
for l in lod0_:0.8 m21_lod1:15 m21_lod2:100; do n=${l%%:*}; d=${l##*:}
  R $G $T/lod_$n v:$d:35:10:0.56:0.0:25.7 w=1920 h=1080 spp=16 only=$n ; done
C $E/04-levels-at-distance-1080p.png 3 540 $T/lod_lod0_/v.png $T/lod_m21_lod1/v.png $T/lod_m21_lod2/v.png $T/lod_m21_lod1/v.png@840,480,1080,600 $T/lod_m21_lod2/v.png@940,520,980,560
# 05 the three levels side by side at 1.6 m (what each really is)
for n in lod0_ m21_lod1 m21_lod2; do R $G $T/lodc_$n q3:1.6:-140:18:0.56:-0.02:40 w=700 h=420 spp=14 only=$n; done
C $E/05-levels-close.png 3 420 $T/lodc_lod0_/q3.png $T/lodc_m21_lod1/q3.png $T/lodc_m21_lod2/q3.png
# 06 the fit: the trace (red photograph only, blue model only, dark both) and the model's right side over the photograph
C $E/06-fit-overlay.png 1 350 $B/fit/overlay.png
# 07 dated photographs (US Army, 1980s, public domain) beside renders of the same view
R $B/rifle.blend $T/photo m21side:6.0:0:2:0.56:-0.03:120,m21q:1.8:40:22:0.56:0.0:50 w=900 h=420 spp=20 bg=0.85,0.85,0.83 ground=0
C $E/07-photo-1980s-vs-render.png 2 300 docs/ngc1980/reference/m14/m21-army-1980s-side-pd.jpg $T/photo/m21side.png docs/ngc1980/reference/m14/m21-army-1980s-1-pd.jpg $T/photo/m21q.png
# 08 from the eye: at the telescope's eye relief (caps open; Blender draws the glass dark: the program draws the
# picture), and on the iron sights' line under the telescope
R $B/rifle.blend $T/eye eye_scope:0.0005:90:0:0.224:0.064:24,eye_irons:0.0005:90:0:0.270:0.029:24 w=900 h=600 spp=20 pose=$OPEN
C $E/08-from-the-eye.png 2 600 $T/eye/eye_scope.png $T/eye/eye_irons.png
ls -la $E
