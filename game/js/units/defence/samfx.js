// (ngc/look-sams) What a surface-to-air missile looks like in flight, driven by the SIMULATED missile (brain.js
// updateMissiles, or sr71play.js's long-range SAMs): this file never decides where a missile goes, it only draws the
// round at the position / direction it is handed and shows the phases of its motor:
//   launch    booster flash at the rail, the blast of dust and smoke off the ground round the launcher
//   boost     a long bright booster flame and the thick white booster smoke (SA-2: the "flying telephone pole" trail)
//   staging   (two-stage rounds) the spent booster drops off, tumbling, trailing a little smoke, and falls to the ground;
//             the sustainer lights: a smaller flame, a thinner grey trail - course changes show as bends in the trail
//   coast     motor out: no flame, no new smoke (the trail it laid hangs and drifts)
//   end       'hit' / 'self' (proximity fuse or command self-destruct: a dark airburst with fragments) / 'ground'
// Particles go through the game's pooled GPU point sprites (fx.add additive glow, fx.mix smoke; fixed pools, no
// allocation per puff), with the puff spacing set per phase so a trail stays a line at any frame rate and the count
// per missile is bounded (PERF-BUDGETS: < ~600 live puffs per SA-2, < ~150 per small missile).
import * as THREE from 'three';

const rnd = (a = 1, b) => b === undefined ? Math.random() * a : a + Math.random() * (b - a);
const _v = new THREE.Vector3(), _w = new THREE.Vector3(), _t = new THREE.Vector3();

// per kind: boost / sustain end times (s), plume lengths and colours, smoke puffs (spacing m, size, life, grey), burst size
export const SAMFX = {
  sa2: { boost: 3.0, sustain: 13, stages: 2, flameB: 7.5, flameS: 2.6, rB: 0.42, rS: 0.2, tail: 5.3, susTail: 2.25,
    smokeB: { gap: 2.5, s0: 5, s1: 15, life: 9, g: 0.9, a: 0.9 }, smokeS: { gap: 3, s0: 3.5, s1: 8.5, life: 4, g: 0.8, a: 0.7 }, burst: 2.2 },
  hawk: { boost: 2.2, sustain: 9, stages: 1, flameB: 4.2, flameS: 1.8, rB: 0.22, rS: 0.13, tail: 2.6, susTail: 2.6,
    smokeB: { gap: 2.4, s0: 3, s1: 9, life: 7, g: 0.9, a: 0.8 }, smokeS: { gap: 4, s0: 2.6, s1: 6.5, life: 4, g: 0.82, a: 0.6 }, burst: 1.3 },
  // (the TALON's dart is unpowered after the booster: flameS / smokeS here are the tracer the game keeps on it)
  talon: { boost: 1.1, sustain: 6.5, stages: 2, flameB: 2.2, flameS: 0.35, rB: 0.12, rS: 0.04, tail: 1.6, susTail: 0.25,
    smokeB: { gap: 1.2, s0: 1.2, s1: 4, life: 4, g: 0.86, a: 0.7 }, smokeS: { gap: 2.5, s0: 0.5, s1: 1.6, life: 1.6, g: 0.9, a: 0.3 }, burst: 0.8 },
};

let flameGeo = null;
function flameMesh(color, opacity) {
  flameGeo ||= new THREE.ConeGeometry(1, 1, 9, 1, true).rotateX(Math.PI / 2).translate(0, 0, 0.5);   // base at z = 0, tip at z = 1 (aft)
  const m = new THREE.Mesh(flameGeo, new THREE.MeshBasicMaterial({ color, transparent: true, opacity, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide }));
  m.frustumCulled = false; return m;
}

// scene, fx: the game's; kind: SAMFX key; o: { body: Object3D to fly (its -z = forward, origin = the simulated point),
//   booster: the child to drop at staging (two-stage kinds), ground(x, z) for the falling booster }
export function createSamVisual(scene, fx, kind, o) {
  const K = o.timing ? { ...(SAMFX[kind] || SAMFX.talon), ...o.timing } : SAMFX[kind] || SAMFX.talon, body = o.body;   // timing: { boost, sustain } for a host's own flight model
  scene.add(body);
  const fB = flameMesh(0xff9a3c, 0.8), fBc = flameMesh(0xfff0c8, 0.95), fS = flameMesh(0xff9040, 0.75);
  fB.position.z = K.tail; fBc.position.z = K.tail; fS.position.z = K.susTail;
  body.add(fB); body.add(fBc); body.add(fS); fS.visible = false;
  let staged = K.stages < 2 || !o.booster, smokeAcc = 0, drop = null;
  const lastP = new THREE.Vector3(), V = {
    kind, mesh: body, age: 0, phase: 'boost', lastSet: false,
    // a launch: flash at the tail, dust and smoke blown out over the ground round the rail (railTail: world point)
    launch(railTail, dir, groundY) {
      if (!fx) return;
      fx.add.spawn(railTail.x, railTail.y, railTail.z, 0, 0, 0, 0.25, 6 * K.burst, 12 * K.burst, 1, 0.82, 0.5, 1);
      const gy = groundY ?? railTail.y - 2;
      const n = kind === 'talon' ? 10 : 34;
      for (let i = 0; i < n; i++) {
        const a = rnd(6.283), sp = rnd(4, 14) * K.burst * 0.6;
        fx.mix.spawn(railTail.x + rnd(-1, 1), gy + rnd(0.2, 1.2), railTail.z + rnd(-1, 1), Math.cos(a) * sp - dir.x * 6, rnd(0.6, 2.5), Math.sin(a) * sp - dir.z * 6, rnd(3, 7), 1.5 * K.burst, 9 * K.burst, .74, .69, .58, 0.7, -0.15, 0.9, 0.6);   // dust
      }
      for (let i = 0; i < n * 0.6; i++) fx.mix.spawn(railTail.x + rnd(-0.6, 0.6), railTail.y + rnd(-0.4, 0.6), railTail.z + rnd(-0.6, 0.6), -dir.x * rnd(3, 10) + rnd(-2, 2), rnd(0.5, 3), -dir.z * rnd(3, 10) + rnd(-2, 2), rnd(4, 8), 2 * K.burst, 8 * K.burst, .9, .9, .88, 0.75, -0.08, 0.8, 0.5);   // booster smoke
    },
    // one frame of flight: p (world, the simulated point), dir (unit), spd (m/s)
    step(p, dir, spd, dt) {
      V.age += dt;
      body.position.copy(p); _t.copy(p).sub(dir); body.lookAt(_t);
      if (!V.lastSet) { lastP.copy(p); V.lastSet = true; }
      const boost = V.age < K.boost, sus = !boost && V.age < K.sustain && K.flameS > 0;
      V.phase = boost ? 'boost' : sus ? 'sustain' : 'coast';
      // staging: the booster leaves as a free body
      if (!boost && !staged) {
        staged = true; const b = o.booster;
        b.updateMatrixWorld(true); const wp = b.getWorldPosition(new THREE.Vector3()), wq = b.getWorldQuaternion(new THREE.Quaternion());
        b.parent.remove(b); b.position.copy(wp); b.quaternion.copy(wq); scene.add(b);
        drop = { b, v: dir.clone().multiplyScalar(spd * 0.8), w: new THREE.Vector3(rnd(-1.5, 1.5), rnd(-0.5, 0.5), rnd(-1.5, 1.5)), t: 0 };
        if (fx) { fx.add.spawn(wp.x, wp.y, wp.z, 0, 0, 0, 0.2, 3 * K.burst, 5 * K.burst, 1, 0.8, 0.5, 1); for (let i = 0; i < 8; i++) fx.mix.spawn(wp.x, wp.y, wp.z, rnd(-3, 3), rnd(-3, 3), rnd(-3, 3), rnd(3, 6), 2, 7 * K.burst, .85, .85, .83, 0.6, -0.05, 0.6, 0.4); }
      }
      // flames: flicker; length from the phase
      fB.visible = fBc.visible = boost; fS.visible = sus;
      if (boost) { const k = 0.85 + Math.random() * 0.3; fB.scale.set(K.rB * 1.4, K.rB * 1.4, K.flameB * k); fBc.scale.set(K.rB * 0.6, K.rB * 0.6, K.flameB * 0.45 * k); }
      if (sus) { const k = 0.8 + Math.random() * 0.4; fS.scale.set(K.rS * 1.3, K.rS * 1.3, K.flameS * k); }
      if (fx) {
        // the glow at the nozzle
        _v.set(0, 0, boost ? K.tail + 0.4 : K.susTail + 0.2).applyQuaternion(body.quaternion).add(p);
        if (boost || sus) fx.add.spawn(_v.x, _v.y, _v.z, 0, 0, 0, Math.max(0.05, dt * 1.5), boost ? 4.5 * K.burst : 1.8 * K.burst, boost ? 3 * K.burst : 1.2 * K.burst, 1, 0.85, 0.55, 1);
        // the smoke trail, puffs laid along the step behind the nozzle
        const S = boost ? K.smokeB : sus ? K.smokeS : null;
        if (S) {
          const L = lastP.distanceTo(p); smokeAcc += L;
          let n = 0;
          while (smokeAcc >= S.gap && n < 30) {
            smokeAcc -= S.gap; n++;
            const t = 1 - smokeAcc / Math.max(L, 1e-3);
            _w.copy(lastP).lerp(p, Math.min(1, Math.max(0, t))); _w.addScaledVector(dir, -(boost ? K.tail + 1 : K.susTail + 0.5));
            const g = S.g * rnd(0.94, 1.04);
            fx.mix.spawn(_w.x + rnd(-.3, .3), _w.y + rnd(-.3, .3), _w.z + rnd(-.3, .3), rnd(-.4, .4), rnd(0, .5), rnd(-.4, .4), S.life * rnd(0.8, 1.2), S.s0, S.s1, g, g, g * 0.99, S.a, -0.06, 0.4, 0.7);
          }
        } else smokeAcc = 0;
      }
      lastP.copy(p);
      stepDrop(dt);
    },
    // the round is gone: how = 'hit' | 'self' | 'ground'; the brain / host already did the game's explosion
    end(how, p) {
      if (fx && p && how !== 'ground') {
        const s = K.burst;
        fx.add.spawn(p.x, p.y, p.z, 0, 0, 0, 0.18, 7 * s, 16 * s, 1, 0.78, 0.42, 1);
        for (let i = 0; i < 14 * s; i++) { const a = rnd(6.283), e = rnd(-1, 1), sp = rnd(1, 4); fx.mix.spawn(p.x + rnd(-2, 2) * s, p.y + rnd(-2, 2) * s, p.z + rnd(-2, 2) * s, Math.cos(a) * sp, e * sp, Math.sin(a) * sp, rnd(6, 12), 3 * s, 10 * s, .22, .21, .2, 0.55, -0.05, 0.8, 0.8); }   // the dark burst cloud (grey-black, soft)
        for (let i = 0; i < 24 * s; i++) { const a = rnd(6.283), e = rnd(-1, 1), sp = rnd(40, 90); fx.add.spawn(p.x, p.y, p.z, Math.cos(a) * sp * Math.sqrt(1 - e * e), e * sp, Math.sin(a) * sp * Math.sqrt(1 - e * e), rnd(0.2, 0.5), 0.5, 0.2, 1, 0.75, 0.4, 1, 6, 0.3); }   // fragments
      }
      body.parent && body.parent.remove(body);
      V.done = true;
      if (!drop) V.dead = true;   // a falling booster keeps the visual alive (tick() steps it)
    },
    // after end(): keep the dropped booster falling; returns false once nothing is left
    tick(dt) { stepDrop(dt); return !!drop; },
    dropPos: () => drop ? drop.b.position : null,   // (tests: where the spent booster is)
    dispose() { body.parent && body.parent.remove(body); if (drop) { scene.remove(drop.b); drop = null; } V.done = V.dead = true; },
  };
  function stepDrop(dt) {
    if (!drop) return;
    const d = drop; d.t += dt;
    d.v.multiplyScalar(Math.exp(-0.25 * dt)); d.v.y -= 9.81 * dt;
    d.b.position.addScaledVector(d.v, dt); d.b.rotation.x += d.w.x * dt; d.b.rotation.y += d.w.y * dt; d.b.rotation.z += d.w.z * dt;
    if (fx && d.t < 2.5 && Math.random() < 0.6) fx.mix.spawn(d.b.position.x, d.b.position.y, d.b.position.z, 0, 0.3, 0, rnd(2, 4), 0.8, 3, .7, .7, .68, 0.4, -0.05, 0.5, 0.5);
    const gy = o.ground ? o.ground(d.b.position.x, d.b.position.z) : 0;
    if (d.b.position.y < gy + 0.3 || d.t > 25) {
      if (fx && d.b.position.y < gy + 2) { for (let i = 0; i < 10; i++) fx.mix.spawn(d.b.position.x, gy + 0.4, d.b.position.z, rnd(-3, 3), rnd(1, 4), rnd(-3, 3), rnd(2, 4), 1, 5, .5, .43, .33, 0.6, 0.5, 1.5, 0.5); }
      scene.remove(d.b); drop = null; if (V.done) V.dead = true;
    }
  }
  return V;
}
