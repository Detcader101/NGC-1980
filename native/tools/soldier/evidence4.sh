#!/bin/sh
# soldier4: the motion's sheets, rendered in Blender (Cycles, CPU, 2 threads) from the crate's own pose
# (examples/posedump.rs -> dump_preview.py -> render_pose.py -> compose.py), one process at a time, no game window.
#   native/tools/soldier/evidence4.sh WORK FIRST_DUMP
# WORK: a scratch folder; FIRST_DUMP: the first pass's dump (posedump.json made at 023b041b, before this job's change:
# `git archive 023b041b native | tar -x -C X; cd X/native; cargo run --release -p ngc-soldier --example posedump -- D`).
# Writes docs/ngc1980/evidence/native-soldier4/*.png.
set -e
cd "$(dirname "$0")/../../.."
W="${1:?WORK}"; FIRST="${2:?FIRST_DUMP}"
BPY="nice -n 19 $HOME/.local/share/ngc1980/blender-python"
E=docs/ngc1980/evidence/native-soldier4; mkdir -p "$E" "$W"
export PATH="$HOME/.cargo/bin:$PATH"
(cd native && nice -n 10 cargo run -j 4 --release -q -p ngc-soldier --example posedump -- "$W/new.json" walk stand aim \
  crouch crouchaim prone gait_walk gait_run gait_back_walk gait_side_walk gait_crouch_walk drill lean slope stair)
$BPY native/tools/soldier/dump_preview.py "$W/new.json" "$W/pn" | tail -1
$BPY native/tools/soldier/dump_preview.py "$FIRST" "$W/pf" | tail -1
R() { d="$1"; o="$2"; shift 2; $BPY native/tools/soldier/render_pose.py "$d" "$o" "$@" 2>&1 | grep -cE "^rendered" || true; }
C() { $BPY native/tools/soldier/compose.py "$@" 2>&1 | grep -E "composed|Error" || true; }
# 01-05: each posture, the first pass (upper row) against this one (lower row): front, side, three-quarter, above
for p in stand:119 aim:119 crouch:119 crouchaim:119 prone:179; do
  n=${p%%:*}; f=${p##*:}
  for src in pf pn; do R "$W/$src" "$W/r_$src" $n:$f:front $n:$f:side $n:$f:q3 $n:$f:top; done
done
i=1
for n in stand aim crouch crouchaim prone; do
  set --
  for src in pf pn; do for v in front side q3 top; do set -- "$@" "$W/r_$src/$n-$( [ $n = prone ] && echo 179 || echo 119 )-$v.png"; done; done
  C "$E/0$i-posture-$n-first-vs-new.png" 4 420 "$@"; i=$((i + 1))
done
# 06: the walk from the side, eight moments of one cycle (first pass above, this pass below; the same script)
set --
for src in pf pn; do
  R "$W/$src" "$W/w_$src" walk:180:side walk:188:side walk:195:side walk:203:side walk:210:side walk:218:side walk:225:side walk:233:side
  for f in 180 188 195 203 210 218 225 233; do set -- "$@" "$W/w_$src/walk-$f-side.png"; done
done
C "$E/06-walk-side-first-vs-new.png" 8 300 "$@"
# 07: the run (first pass: its tour's run; this pass: the run held), eight moments of a cycle
R "$W/pf" "$W/run_pf" tour:240:side tour:245:side tour:250:side tour:255:side tour:260:side tour:265:side tour:270:side tour:275:side
R "$W/pn" "$W/run_pn" gait_run:240:side gait_run:245:side gait_run:250:side gait_run:255:side gait_run:260:side gait_run:265:side gait_run:270:side gait_run:275:side
set --
for f in 240 245 250 255 260 265 270 275; do set -- "$@" "$W/run_pf/tour-$f-side.png"; done
for f in 240 245 250 255 260 265 270 275; do set -- "$@" "$W/run_pn/gait_run-$f-side.png"; done
C "$E/07-run-side-first-vs-new.png" 8 300 "$@"
# 08: backward, sideways and crouched walking (this pass's own clips; the first pass ran the forward clips reversed
# or turned): four moments each, from the side (backward, crouched) and the front (sideways)
R "$W/pn" "$W/g_pn" gait_back_walk:240:side gait_back_walk:248:side gait_back_walk:255:side gait_back_walk:263:side \
  gait_side_walk:240:front gait_side_walk:245:front gait_side_walk:250:front gait_side_walk:255:front \
  gait_crouch_walk:240:side gait_crouch_walk:248:side gait_crouch_walk:257:side gait_crouch_walk:265:side
set --
for f in 240 248 255 263; do set -- "$@" "$W/g_pn/gait_back_walk-$f-side.png"; done
for f in 240 245 250 255; do set -- "$@" "$W/g_pn/gait_side_walk-$f-front.png"; done
for f in 240 248 257 265; do set -- "$@" "$W/g_pn/gait_crouch_walk-$f-side.png"; done
C "$E/08-back-side-crouch-walks.png" 4 340 "$@"
# 09-11: the stance changes as strips of six (the drill: down to a knee 1.0 s, to prone 4.0 s, up 7.0 s, walking off
# 9.0 s), three-quarter from his right at 3.5 m; the first pass's from its tour (crouch 15.0, prone 18.5, up 22.0)
V="3.5,55,1.1,0.7,40"
R "$W/pn" "$W/t_pn" drill:58:$V drill:62:$V drill:66:$V drill:70:$V drill:74:$V drill:80:$V \
  drill:238:$V drill:248:$V drill:258:$V drill:268:$V drill:278:$V drill:292:$V \
  drill:418:$V drill:432:$V drill:446:$V drill:460:$V drill:474:$V drill:492:$V \
  drill:540:$V drill:552:$V drill:564:$V drill:576:$V drill:588:$V drill:600:$V
R "$W/pf" "$W/t_pf" tour:898:$V tour:902:$V tour:906:$V tour:910:$V tour:914:$V tour:920:$V \
  tour:1108:$V tour:1118:$V tour:1128:$V tour:1138:$V tour:1148:$V tour:1162:$V \
  tour:1318:$V tour:1332:$V tour:1346:$V tour:1360:$V tour:1374:$V tour:1392:$V
VV=$(echo $V | tr ',' '_')
strip() { out="$1"; src="$2"; clip="$3"; shift 3; set -- ; for f in $FR; do set -- "$@" "$W/$src/$clip-$(printf %03d $f)-$VV.png"; done; echo "$@"; }
FR="898 902 906 910 914 920"; A=$(strip x t_pf tour); FR="58 62 66 70 74 80"; B=$(strip x t_pn drill)
C "$E/09-stand-to-knee-first-vs-new.png" 6 300 $A $B
FR="1108 1118 1128 1138 1148 1162"; A=$(strip x t_pf tour); FR="238 248 258 268 278 292"; B=$(strip x t_pn drill)
C "$E/10-to-prone-first-vs-new.png" 6 300 $A $B
FR="1318 1332 1346 1360 1374 1392"; A=$(strip x t_pf tour); FR="418 432 446 460 474 492"; B=$(strip x t_pn drill)
FR2="540 552 564 576 588 600"; FR=$FR2; Cc=$(strip x t_pn drill)
C "$E/11-up-and-walk-off-first-vs-new.png" 6 300 $A $B $Cc
# 12: the lean at both ends (aimed, standing), from the front and from behind
R "$W/pn" "$W/l_pn" lean:110:front lean:110:back lean:206:front lean:206:back
C "$E/12-lean-left-right.png" 4 420 "$W/l_pn/lean-110-front.png" "$W/l_pn/lean-110-back.png" "$W/l_pn/lean-206-front.png" "$W/l_pn/lean-206-back.png"
# 13: under the feet: walking up the 20 degree slope and the stair, from the side
GROUND=slope R "$W/pn" "$W/s_pn" slope:150:side slope:160:side slope:170:side slope:180:side
GROUND=stair R "$W/pn" "$W/st_pn" stair:120:side stair:135:side stair:150:side stair:165:side
C "$E/13-slope-and-stair.png" 4 360 "$W/s_pn/slope-150-side.png" "$W/s_pn/slope-160-side.png" "$W/s_pn/slope-170-side.png" "$W/s_pn/slope-180-side.png" \
  "$W/st_pn/stair-120-side.png" "$W/st_pn/stair-135-side.png" "$W/st_pn/stair-150-side.png" "$W/st_pn/stair-165-side.png"
# 14: the hands and the face on the rifle, aimed: first pass and this one, from his right front and his left
for src in pf pn; do R "$W/$src" "$W/h_$src" aim:119:face aim:119:0.75,-50,1.3,1.3,50:600:600 aim:119:0.6,30,1.2,1.15,50:600:600; done
C "$E/14-hands-first-vs-new.png" 3 420 "$W/h_pf/aim-119-face.png" "$W/h_pf/aim-119-0.75_-50_1.3_1.3_50.png" "$W/h_pf/aim-119-0.6_30_1.2_1.15_50.png" \
  "$W/h_pn/aim-119-face.png" "$W/h_pn/aim-119-0.75_-50_1.3_1.3_50.png" "$W/h_pn/aim-119-0.6_30_1.2_1.15_50.png"
echo "sheets in $E"
