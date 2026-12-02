// NGC-1980 ngc/marine-polish: the first-person hands when they are not on the rifle for a while - climbing a ladder,
// swimming, and self aid. Runs after viewmodel.js's update (and throwvm.js's) and takes the hands over:
//   'ladder'  the rifle slung (not drawn), both hands on the rails in front, hand over hand: a hand GRIPS while the body
//             climbs past it (so it stays put on the rail: it moves down in the view exactly as fast as you climb), then
//             lets go and reaches up for the next hold, the other hand half a cycle behind (FM 21-20 style ladder
//             climbing: three points of contact)
//   'swim'    the rifle slung across the back (a Marine swims in utilities and boots: FM 21-20 / the USMC water survival
//             syllabus): a breaststroke - hands together forward, sweep out and round, back under the chin; sculling
//             circles when he is only treading water
//   'aid'     self aid: the rifle lowered (throwvm.js lowers it), both hands on the wound (a leg, an arm, the chest) with
//             the OD field dressing in the right hand while a dressing is going on (FM 21-11)
// The positions are in a BODY frame (yaw only, the eye at the origin) and turned into camera space with the view pitch,
// so looking up a ladder the hands stay on the rails instead of floating up with the view.
//   const BV = createBodyVM(vm);   each frame after vm.update / TV.update: BV.update(dt, st)
//   st: null | { mode: 'ladder' | 'swim' | 'aid', pitch (rad), climbY (m: the walker's height on the ladder), speed (m/s),
//         region ('legL' | 'legR' | 'armL' | 'armR' | 'thorax' | 'stomach' | 'head'), item ('dress' | 'tq' | ...) }
import * as THREE from 'three';
import { solveArm } from './viewmodel.js';
import { FIG } from './meshkit.js';

const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), sstep = t => t * t * (3 - 2 * t), lerp = (a, b, t) => a + (b - a) * t;
const frac = x => x - Math.floor(x);
const RUNG = 0.6;          // m of climb per hand cycle (two rungs of a ~0.3 m pitch ladder)
const GRIP = 0.6;          // fraction of the cycle the hand holds the rail (0.36 m of climb past it), the rest is the reach up
export function createBodyVM(vm) {
  const BV = { k: 0, mode: null, t: 0, swimPh: 0, scullPh: 0 };
  const last={mode:null,pitch:0,climbY:0,speed:0,region:'legL',item:null};
  const _p = new THREE.Vector3(), _q = new THREE.Quaternion(), _qp = new THREE.Quaternion(), _e = new THREE.Euler(), _wr = new THREE.Vector3(), X = new THREE.Vector3(1, 0, 0);
  const _shoulder = new THREE.Vector3(), _pole = new THREE.Vector3();
  const _from = { L: { p: new THREE.Vector3(), q: new THREE.Quaternion() }, R: { p: new THREE.Vector3(), q: new THREE.Quaternion() } };
  // an OD field dressing (the 1980 first field dressing: an olive-drab pad, tails) in the right hand for self aid
  const pad = new THREE.Mesh(new THREE.BoxGeometry(0.075, 0.03, 0.1), new THREE.MeshLambertMaterial({ color: 0x6b6a48, flatShading: true }));
  pad.position.set(-0.02, 0.0, -0.04); pad.visible = false; vm.arms.R.hand.add(pad);
  function setHand(sd, pos, q, pitch, weight) {
    const a = vm.arms[sd]; a.hand.position.copy(pos); a.hand.quaternion.copy(q); a.hand.updateMatrix();
    if (!FIG) { solveArm(a, _wr.copy(a.hand.userData.wrist).applyMatrix4(a.hand.matrix)); return; }
    // Blend from the fitted weapon/throw shoulder to the pitched body shoulder, preserving both boundaries.
    _shoulder.copy(a.sh); _pole.copy(a.pole);
    a.sh.applyAxisAngle(X, -pitch);
    a.sh.lerpVectors(a.up.position, a.sh, weight); a.pole.applyAxisAngle(X, -pitch * weight);
    solveArm(a, _wr.copy(a.hand.userData.wrist).applyMatrix4(a.hand.matrix), true);
    a.sh.copy(_shoulder); a.pole.copy(_pole);
  }
  function fingers(sd, open, weight) {
    if (!FIG) return;
    const hand = vm.arms[sd].hand.userData;
    vm.poseHand?.(sd, lerp(hand.open || 0, open, weight), lerp(hand.index || 0, open, weight));
  }
  // body frame -> camera space (the view pitch), with an Euler for the hand in the body frame
  function put(sd, x, y, z, ex, ey, ez, pitch, w) {
    _p.set(x, y, z).applyAxisAngle(X, -pitch);
    _q.setFromEuler(_e.set(ex, ey, ez, 'XYZ')); _q.premultiply(_qp.setFromAxisAngle(X, -pitch));
    if (w < 1) {   // blend from where viewmodel.js put the hand (on the rifle) to the target
      const f = _from[sd], h = vm.arms[sd].hand;
      f.p.copy(h.position).lerp(_p, w); f.q.copy(h.quaternion).slerp(_q, w); _p.copy(f.p); _q.copy(f.q);
    }
    setHand(sd, _p, _q, pitch, w);
  }
  BV.update = (dt, st) => {
    BV.t += dt;
    const want = st ? 1 : 0;
    // Keep the final body frame through the exit blend. Resetting pitch/rail phase/wound on the first null
    // frame used to snap both hands before their 300 ms return to the weapon had even started.
    if(st){last.mode=st.mode;last.pitch=st.pitch||0;last.climbY=st.climbY||0;last.speed=st.speed||0;last.region=st.region||'legL';last.item=st.item;}
    const pose=st||last;
    BV.k = clamp(BV.k + (want ? dt / 0.25 : -dt / 0.3), 0, 1);
    if (st) BV.mode = st.mode;
    const g = vm.model && vm.model.group;
    // the rifle: slung on a ladder or swimming (not drawn); self aid keeps it lowered on its sling (throwvm.js)
    const hide = BV.k > 0.5 && (BV.mode === 'ladder' || BV.mode === 'swim');
    if (g) g.visible = !hide;
    // An inactive body overlay must not erase the weapon's independent finger pose.
    if (FIG && BV.k <= 0) { BV.mode = null; pad.visible = false; return; }
    // RENDERKIT figures: open hands for the stroke and on a wound, fists on the rails / the rifle
    const shape = BV.k > 0 && (BV.mode === 'swim' || BV.mode === 'aid') ? 'open' : 'grip';
    if (!FIG && vm.handShape) { vm.handShape('L', shape,sstep(BV.k)); vm.handShape('R', shape,sstep(BV.k)); }
    // A rail needs a closed grip and curled index, regardless of the previously held weapon. Blend geometry
    // and wrist together with the body action so entering/exiting a ladder does not pop to a new hand shape.
    if(vm.railGrip){const rail=!FIG&&BV.mode==='ladder'?sstep(BV.k):0;vm.railGrip('L',rail);vm.railGrip('R',rail);}
    if (BV.k <= 0) { BV.mode = null; pad.visible = false; return; }
    const w = sstep(BV.k), pitch = pose.pitch || 0;
    if (FIG) pad.visible = false;
    if (BV.mode === 'ladder') {
      const y = pose.climbY || 0;
      for (const [sd, s, off] of [['L', -1, 0], ['R', 1, 0.5]]) {
        const u = frac(y / RUNG + off);
        // gripping: the hand stays on the rail as the body rises past it; reaching: up to the next hold, off the rail
        const hy = u < GRIP ? 0.08 - u * RUNG : 0.08 - GRIP * RUNG + sstep((u - GRIP) / (1 - GRIP)) * GRIP * RUNG;
        const reach = u < GRIP ? 0 : Math.sin(Math.PI * (u - GRIP) / (1 - GRIP));
        if (FIG) { vm.railGrip?.(sd, w * (1 - reach)); fingers(sd, 0.72 * reach, w); }
        put(sd, s * (0.17 - 0.03 * reach), hy, -0.42 + 0.06 * reach, 0.1, 0, s * 0.08, pitch, w);
      }
    } else if (BV.mode === 'swim') {
      const sp = pose.speed || 0, rate = 0.55 + 0.5 * clamp(sp / 0.9, 0, 1);
      if(st) { BV.swimPh = (BV.swimPh + dt * rate) % 1; if (FIG) BV.scullPh = (BV.scullPh + dt * rate * 1.6) % 1; }
      const ph = BV.swimPh, moving = sp > 0.15;
      for (const [sd, s] of [['L', -1], ['R', 1]]) {
        let x, y, z, rz = s * -1.3;
        if (moving) {   // breaststroke: glide forward (0-0.35), sweep out and round (0.35-0.7), back under the chin (0.7-1)
          if (ph < 0.35) { const t = sstep(ph / 0.35); x = s * lerp(0.08, 0.06, t); y = lerp(-0.26, -0.2, t); z = lerp(-0.28, -0.62, t); }
          else if (ph < 0.7) { const t = sstep((ph - 0.35) / 0.35); x = s * lerp(0.06, 0.42, t); y = lerp(-0.2, -0.3, t); z = lerp(-0.62, -0.38, t); rz = s * -lerp(1.3, 0.4, t); }
          else { const t = sstep((ph - 0.7) / 0.3); x = s * lerp(0.42, 0.08, t); y = lerp(-0.3, -0.26, t); z = lerp(-0.38, -0.28, t); rz = s * -lerp(0.4, 1.3, t); }
        } else {        // treading water: sculling circles in front of the chest
          const a = FIG ? BV.scullPh * Math.PI * 2 : ph * Math.PI * 2 * 1.6; x = s * (0.26 + 0.07 * Math.cos(a)); y = -0.36 + 0.03 * Math.sin(a * 2); z = -0.36 + 0.06 * Math.sin(a);
        }
        fingers(sd, 0.88, w);
        put(sd, x, y, z, -0.2, 0, rz, pitch, w);
      }
    } else if (BV.mode === 'aid') {
      const r = pose.region || 'legL', work = Math.sin(BV.t * 5.5) * 0.012;
      // where the wound is, seen from the eye (body frame, m): looking down at it
      const at = r.startsWith('leg') ? [r === 'legL' ? -0.13 : 0.13, -0.5, -0.42] : r === 'armL' ? [-0.2, -0.42, -0.3] : r === 'armR' ? [0.22, -0.42, -0.26]
        : r === 'head' ? [0.02, -0.12, -0.22] : r === 'stomach' ? [0, -0.58, -0.22] : [0.02, -0.38, -0.2];
      const pk = r === 'armL' ? 'R' : r === 'armR' ? 'L' : null;   // (one hand works on the other arm)
      for (const [sd, s] of [['L', -1], ['R', 1]]) {
        fingers(sd, pk && sd !== pk ? 0.55 : 0.32 + work * 2, w);
        if (pk && sd !== pk) { put(sd, at[0] + s * 0.02, at[1] + 0.02, at[2] + 0.06, 0.4, 0, s * 0.3, pitch, w); continue; }   // the hurt arm held out
        if (vm.handShape && vm.arms[sd].hand.userData.shapes) put(sd, at[0] + s * (pk ? 0.0 : 0.07) + work * s, at[1] + 0.07 + work, at[2] + 0.02, -0.55, 0, s * 1.5, pitch, w);   // RENDERKIT figures: the open hand, palm down on the wound, fingers forward
        else put(sd, at[0] + s * (pk ? 0.0 : 0.07) + work * s, at[1] + 0.05 + work, at[2] - 0.02, 1.0, 0, s * -0.4, pitch, w);
      }
      pad.visible = !!st && (st.item === 'dress' || st.item === 'seal' || st.item === 'pack');
    }
  };
  return BV;
}
