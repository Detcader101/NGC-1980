// damagefx.js - visible damage for every unit's component damage model (ngc/look-damage). One small helper the units
// share so a damaged part shows where it is: smoke, fire, fuel vapour, hydraulic mist, oil smoke and coolant steam
// trail from the part's place on the model (model-frame points or named parts, never new geometry), and a burnt part
// darkens (its materials cloned once, then tinted toward soot).
//
//   const V = createDamageFx(fx, root, { scale })   fx: the game's fx.js (null in node / tests: everything is a no-op)
//   V.emit(id, local[3] | Object3D, kind, k, dt, vel?)   each frame per damaged part (vel: the vehicle's world velocity,
//                                                   the particles inherit part of it: a flame tongue / vapour streak): kind 'smoke' | 'fire' | 'fuel' | 'hyd' |
//                                                   'oil' | 'steam' | 'sparks', k 0..1 (how bad). id keys the emitter's
//                                                   state (its last world point: a fast aircraft gets a continuous streak)
//   V.scorch(obj, k)                                darken a part (k 0..1; 0 restores the original colours)
//   V.count                                         particles spawned so far (benches read it)
// The particles are the game's CPU pools (fx.add: additive flames / sparks, fx.mix: smoke), so the RenderKit fx GPU
// emitters and the CPU effects stay as they are; emission stops beyond FAR m from the listener (fx.ear: the camera).
import * as THREE from 'three';

const rnd = (a, b) => a + Math.random() * (b - a);
const FAR = 2500;
// per kind: particles per second at k = 1, life (s), start / end size (m, times scale), colour, alpha, gravity (- rises),
// drag, wind
const KIND = {
  smoke: { rate: 16, life: [2.2, 4], s0: 0.7, s1: 3.2, col: () => { const g = rnd(0.12, 0.24); return [g, g, g]; }, a: 0.42, grav: -0.35, drag: 0.9, wind: 0.8 },
  oil: { rate: 14, life: [1.4, 2.6], s0: 0.4, s1: 2.0, col: () => { const g = rnd(0.16, 0.22); return [g, g, g * 1.15]; }, a: 0.42, grav: -0.25, drag: 1.1, wind: 0.7 },
  fuel: { rate: 26, life: [1.0, 2.0], s0: 0.35, s1: 2.4, col: () => { const g = rnd(0.82, 0.92); return [g, g, g * 1.02]; }, a: 0.35, grav: 0.0, drag: 1.4, wind: 0.5 },
  hyd: { rate: 16, life: [0.8, 1.6], s0: 0.25, s1: 1.4, col: () => { const g = rnd(0.7, 0.8); return [g * 1.02, g, g * 0.85]; }, a: 0.3, grav: 0.4, drag: 1.4, wind: 0.5 },
  steam: { rate: 18, life: [0.9, 1.8], s0: 0.3, s1: 2.0, col: () => { const g = rnd(0.88, 0.96); return [g, g, g]; }, a: 0.4, grav: -0.9, drag: 1.2, wind: 0.9 },
};

export function createDamageFx(fx, root, { scale = 1 } = {}) {
  const st = new Map(), _w = new THREE.Vector3();
  const V = {
    count: 0,
    emit(id, at, kind, k, dt, vel = null) {
      if (!fx || !root || k <= 0 || dt <= 0) return;
      if (at && /** @type {any} */ (at).isObject3D) /** @type {any} */ (at).getWorldPosition(_w);
      else { const a = /** @type {number[]} */ (at); _w.set(a[0], a[1], a[2]); root.updateWorldMatrix(true, false); _w.applyMatrix4(root.matrixWorld); }
      if (fx.ear && _w.distanceTo(fx.ear) > FAR * Math.max(1, scale)) { st.delete(id); return; }
      let s = st.get(id); if (!s) { s = { x: _w.x, y: _w.y, z: _w.z, acc: 0 }; st.set(id, s); }
      // a jump (respawn, fast-forward, teleport): no streak across the sky
      const sp = vel ? Math.hypot(vel.x, vel.y, vel.z) : 0, seg = Math.hypot(_w.x - s.x, _w.y - s.y, _w.z - s.z);
      if (seg > Math.max(30, sp * dt * 2.5)) { s.x = _w.x; s.y = _w.y; s.z = _w.z; }
      const inh = INHERIT[kind] || 0, vx = vel ? vel.x * inh : 0, vy = vel ? vel.y * inh : 0, vz = vel ? vel.z * inh : 0;
      const K = KIND[kind], rate = kind === 'fire' ? 34 : kind === 'sparks' ? 20 : K.rate;
      s.acc += dt * rate * Math.min(1, k);
      const n = Math.min(40, Math.floor(s.acc)); s.acc -= n;
      // spawn along the segment since last frame: a jet at speed leaves a continuous streak, not beads
      for (let i = 0; i < n; i++) {
        // a particle 'spawned' age s ago along the path: placed where it would be now, its life shortened by its age
        const t = (i + Math.random()) / Math.max(1, n), age = (1 - t) * dt, x = s.x + (_w.x - s.x) * t + vx * age, y = s.y + (_w.y - s.y) * t + vy * age, z = s.z + (_w.z - s.z) * t + vz * age;
        V.count++;
        if (kind === 'fire') {
          const L = rnd(0.3, 0.7) - age; if (L > 0.05) fx.add.spawn(x + rnd(-.4, .4) * scale, y + rnd(-.2, .3) * scale, z + rnd(-.4, .4) * scale, vx + rnd(-.6, .6), vy + rnd(1, 3), vz + rnd(-.6, .6), L, 1.2 * scale, 0.35 * scale, 1, rnd(.42, .66), .12, 0.85, -1.5, 1, 0.3);
          if (Math.random() < 0.3) { const d = rnd(.05, .12); fx.mix.spawn(x, y + 0.6 * scale, z, vx * 0.5 + rnd(-.4, .4), vy * 0.5 + rnd(2, 4), vz * 0.5 + rnd(-.4, .4), rnd(3, 6), 1.0 * scale, 6 * scale, d, d, d, 0.6, -0.3, 0.6, 1.2); }
        } else if (kind === 'sparks') {
          fx.add.spawn(x, y, z, vx + rnd(-5, 5), vy + rnd(1, 6), vz + rnd(-5, 5), rnd(0.15, 0.4), 0.22 * scale, 0.1 * scale, 1, rnd(.6, .85), .3, 1, 14, 0.5);
        } else {
          const [r, g, b] = K.col();
          fx.mix.spawn(x + rnd(-.2, .2) * scale, y + rnd(-.1, .2) * scale, z + rnd(-.2, .2) * scale, vx + rnd(-.3, .3), vy + rnd(0.1, 0.6), vz + rnd(-.3, .3), rnd(K.life[0], K.life[1]) * (0.6 + 0.4 * k), K.s0 * scale, K.s1 * scale * (0.6 + 0.6 * k), r, g, b, K.a * (0.5 + 0.5 * k), K.grav, K.drag, K.wind);
        }
      }
      s.x = _w.x; s.y = _w.y; s.z = _w.z;
    },
    // forget an emitter (a repaired part: the next streak starts fresh)
    stop(id) { st.delete(id); },
    scorch(obj, k) {
      if (!obj) return;
      obj.traverse(o => {
        const m = /** @type {any} */ (o).material; if (!m || Array.isArray(m) || !m.color) return;
        const u = o.userData;
        if (!u.dmgMat) { if (k <= 0) return; u.dmgMat = m.clone(); u.dmgCol = m.color.clone(); /** @type {any} */ (o).material = u.dmgMat; }
        u.dmgMat.color.copy(u.dmgCol).lerp(SOOT, Math.min(1, k) * 0.85);
      });
    },
  };
  return V;
}
const SOOT = new THREE.Color(0x15120f);
// how much of the vehicle's velocity a particle keeps at birth (it then slows by its drag: the tongue / streak tapers)
const INHERIT = { fire: 0.9, sparks: 0.8, fuel: 0.75, hyd: 0.6, smoke: 0.45, oil: 0.5, steam: 0.3 };
