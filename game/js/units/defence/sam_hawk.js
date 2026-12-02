// (ngc/look-sams) WESTGATE AFB's air defence: an Improved HAWK assault fire platoon of 1980 (USAF bases overseas were
// covered by Army / allied HAWK batteries; basesr71.js's rule "no enemy SAM reaches her within 15 km of the field
// below 20,000 ft"). Built from the MIM-23 public figures (FAS / Army TM headline data: missile 5.03 m, 0.36 m, span
// 1.19 m; the M192 towed launcher carries three) and dated photos (docs/ngc1980/reference/sams/SOURCES.md). Real metres.
//   3 x M192 launchers (3 MIM-23B each), AN/MPQ-50 PAR (pulse acquisition, rotating), AN/MPQ-48 CWAR (CW acquisition,
//   rotating), AN/MPQ-46 HPIR (the illuminator: two dishes that slew onto the target), the platoon command post van.
// Game level: it does not search on its own (nothing hostile flies near the base outside the SR-71 sorties); a host
// hands it a target (engage(getPos, onKill)) and it lays the HPIR and a launcher on it, fires, and the round flies a
// plain pursuit to the target point (samfx.js draws it). Reload is timed (a round reappears on the rail every RELOAD s;
// the M501 loader is not modelled - open item).
import * as THREE from 'three';
import { paint, basic, box, cyl, prism, group, bake } from './kit.js';
import { createSamVisual } from './samfx.js';

const D2R = Math.PI / 180, clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const angDiff = (a, b) => { let d = (b - a) % (2 * Math.PI); if (d > Math.PI) d -= 2 * Math.PI; if (d < -Math.PI) d += 2 * Math.PI; return d; };
export const HAWK = { MSL_L: 5.03, MSL_D: 0.36, SPAN: 1.19, SPEED: 1500, RELOAD: 45, TIMEOUT: 16 };
const P = {
  od: paint(0x4b5132), odDark: paint(0x3a3f28), steel: paint(0x5a5d5e, 0.8), black: paint(0x151617, 0.3, { mud: 0 }), rubber: paint(0x1c1c1b, 0.4, { chip: 0 }),
  white: paint(0xeceee8, 0.3, { mud: 0.05, chip: 0.1 }), mesh: paint(0x6d7466, 0.6, { mud: 0.2 }), yellow: paint(0xb89a2a, 0.5), radome: paint(0xd8d4c4, 0.4),
};

// MIM-23B: long body, short nose ogive, four long-chord delta wings with elevons, the boost-sustain motor nozzle
export function buildHawkMissile() {
  const H = HAWK, g = new THREE.Group(), b = group(g); b.userData.part = true;
  const r = H.MSL_D / 2, z0 = -H.MSL_L / 2, z1 = H.MSL_L / 2;
  cyl(b, P.radome, r, 0.02, 0.85, 0, 0, z0 + 0.425, 'z', 12);
  cyl(b, P.white, r, r, H.MSL_L - 0.85, 0, 0, (z0 + 0.85 + z1) / 2, 'z', 12);
  cyl(b, P.yellow, r + 0.004, r + 0.004, 0.08, 0, 0, z0 + 1.3, 'z', 12);   // the warhead band
  for (let k = 0; k < 4; k++) {
    const f = group(b); f.rotation.z = k * Math.PI / 2 + Math.PI / 4;
    prism(f, P.white, [[z1 - 2.1, r], [z1 - 0.55, H.SPAN / 2], [z1 - 0.12, H.SPAN / 2], [z1 - 0.12, r]], 0.02);
  }
  cyl(b, P.black, r * 0.7, r * 0.8, 0.1, 0, 0, z1 + 0.04, 'z', 10);
  bake(g, { seed: 23, mudH: 0.01 });
  return g;
}
function wheelPair(p, x, z, d = 0.9, w = 1.9) { for (const sd of [-1, 1]) { cyl(p, P.rubber, d / 2, d / 2, 0.28, x + sd * w / 2, d / 2, z, 'x', 12); cyl(p, P.odDark, d * 0.25, d * 0.25, 0.3, x + sd * w / 2, d / 2, z, 'x', 8); } cyl(p, P.odDark, 0.06, 0.06, w, x, d / 2, z, 'x', 6); }
function trailer(p, w, l, h = 1.0) { wheelPair(p, 0, l * 0.25, 0.9, w); box(p, P.odDark, w - 0.3, 0.2, l, 0, 0.75, 0); cyl(p, P.odDark, 0.05, 0.05, 2.0, 0, 0.6, -l / 2 - 0.9, 'z', 6); for (const sd of [-1, 1]) for (const z of [-l / 2 + 0.3, l / 2 - 0.3]) cyl(p, P.steel, 0.05, 0.05, 0.8, sd * (w / 2 - 0.1), 0.4, z, 'y', 6); return 0.85 + h; }

function buildM192(parent, x, z, ry) {
  const root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  // carriage: a cross of outriggers with jack pads, the pedestal
  for (const a of [0, Math.PI / 2]) { const bb = box(root, P.odDark, 0.3, 0.25, 5.0, 0, 0.3, 0); bb.rotation.y = a + Math.PI / 4; }
  for (let k = 0; k < 4; k++) { const a = Math.PI / 4 + k * Math.PI / 2; cyl(root, P.steel, 0.25, 0.28, 0.06, Math.sin(a) * 2.4, 0.03, Math.cos(a) * 2.4, 'y', 8); }
  wheelPair(root, 0, 1.2, 0.85, 2.3);
  cyl(root, P.od, 0.75, 0.85, 0.6, 0, 0.7, 0, 'y', 14);
  const az = group(root, 0, 1.0, 0); az.userData.part = true;
  cyl(az, P.od, 0.7, 0.75, 0.25, 0, 0.12, 0, 'y', 14);
  for (const sd of [-1, 1]) prism(az, P.od, [[-0.6, 0.2], [-0.3, 1.0], [0.4, 1.0], [0.7, 0.2]], 0.15, sd * 0.45);
  box(az, P.odDark, 0.7, 0.5, 0.6, 0, 0.45, 0.7);
  const el = group(az, 0, 1.0, 0); el.userData.part = true;
  cyl(el, P.steel, 0.1, 0.1, 1.2, 0, 0, 0, 'x', 8);
  // the yoke and three launch beams, the rounds hung UNDER them (photographs: Stevnsfort, 2015): one beam high in the
  // middle, two lower outboard
  box(el, P.od, 1.7, 0.2, 0.45, 0, 0.1, 0); box(el, P.od, 0.2, 0.9, 0.45, 0, 0.5, 0);
  const slots = [];
  for (const [sx, sy] of [[-0.66, 0.3], [0, 0.95], [0.66, 0.3]]) { box(el, P.odDark, 0.16, 0.2, 3.0, sx, sy, -0.7); const s = group(el, sx, sy - 0.1 - HAWK.MSL_D / 2 - 0.02, -0.9); slots.push(s); }
  return { root, az, el, slots };
}
function buildPAR(parent, x, z, ry) {
  const root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  const top = trailer(root, 2.2, 4.2);
  box(root, P.od, 1.8, 1.0, 2.6, 0, top - 0.5, 0.4);
  cyl(root, P.steel, 0.25, 0.3, 1.2, 0, top + 0.6, -0.4, 'y', 10);
  const rot = group(root, 0, top + 1.2, -0.4); rot.userData.part = true;
  // the reflector: a wide, shallow curved dish (made of tilted panels), the feed on a boom
  for (let i = -4; i <= 4; i++) { const a = i * 0.09, p = box(rot, P.mesh, 0.55, 1.6, 0.05, Math.sin(a) * 2.6, 0.9, -Math.cos(a) * 0.5 + 0.5 - 0.5, 0, a); p.rotation.x = -0.15; }
  box(rot, P.steel, 4.6, 0.08, 0.08, 0, 0.1, 0.1); box(rot, P.steel, 0.1, 1.7, 0.1, 0, 0.9, 0.15);
  cyl(rot, P.steel, 0.04, 0.04, 1.6, 0, 0.6, -0.9, 'z', 6); box(rot, P.black, 0.35, 0.25, 0.25, 0, 0.55, -1.7);
  return { root, rot };
}
function buildCWAR(parent, x, z, ry) {
  const root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  const top = trailer(root, 2.0, 3.6);
  box(root, P.od, 1.6, 0.8, 2.2, 0, top - 0.6, 0.3);
  cyl(root, P.steel, 0.2, 0.25, 0.8, 0, top + 0.4, -0.3, 'y', 10);
  const rot = group(root, 0, top + 0.8, -0.3); rot.userData.part = true;
  for (const y of [0.35, 1.15]) { box(rot, P.od, 1.6, 0.7, 0.35, 0, y, 0); box(rot, P.mesh, 1.5, 0.6, 0.02, 0, y, -0.19); }   // transmit + receive antennas, stacked
  return { root, rot };
}
function buildHPIR(parent, x, z, ry) {
  const root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  const top = trailer(root, 2.1, 3.8);
  box(root, P.od, 1.7, 0.9, 2.4, 0, top - 0.55, 0.3);
  const az = group(root, 0, top, -0.2); az.userData.part = true;
  cyl(az, P.od, 0.45, 0.5, 0.5, 0, 0.25, 0, 'y', 12); box(az, P.odDark, 0.9, 0.9, 0.6, 0, 0.9, 0);
  const el = group(az, 0, 1.2, 0); el.userData.part = true;
  cyl(el, P.steel, 0.08, 0.08, 2.6, 0, 0, 0, 'x', 8);
  for (const sx of [-0.8, 0.8]) { cyl(el, P.od, 0.78, 0.7, 0.45, sx, 0, -0.1, 'z', 18); cyl(el, P.mesh, 0.68, 0.68, 0.02, sx, 0, -0.33, "z", 18); cyl(el, P.black, 0.04, 0.04, 0.5, sx, 0, -0.3, 'z', 6); }   // transmit / receive dishes, deep drums (photo: Stevnsfort 2015)
  return { root, az, el };
}

// the platoon: launchers in a shallow arc in front (-z), the radars and the command post behind
export function buildHawkBattery() {
  const g = new THREE.Group(), lnch = [];
  for (const [x, z] of [[-34, -26], [0, -36], [34, -26]]) lnch.push(buildM192(g, x, z, 0));
  const par = buildPAR(g, -18, 10, 0.3), cwar = buildCWAR(g, 18, 10, -0.3), hpir = buildHPIR(g, 0, -6, 0);
  const pcp = group(g, 0, 0, 18); pcp.userData.part = true; { const top = trailer(pcp, 2.3, 5.0, 2.0); box(pcp, P.od, 2.3, 2.0, 5.0, 0, top - 1.0, 0); cyl(pcp, P.steel, 0.04, 0.04, 3, 0.8, top + 1.5, 1.8, 'y', 5); }
  bake(g, { seed: 1960, mudH: 0.8 });
  for (const L of lnch) { L.msl = L.slots.map(s => { const m = buildHawkMissile(); s.add(m); return m; }); L.azA = 0; L.elA = 12 * D2R; L.el.rotation.x = L.elA; L.reloadT = 0; }
  g.userData = { lnch, par, cwar, hpir, pcp };
  return g;
}

// the battery's behaviour. host: { scene, fx, ground(x, z), sfx?, hear?(x, y, z, r) }
export function createHawkBattery(host, x, y, z, yaw) {
  const g = buildHawkBattery(); g.position.set(x, y, z); g.rotation.y = yaw; host.scene.add(g); g.updateMatrixWorld(true);
  const U = g.userData, flights = [], jobs = [];
  const _v = new THREE.Vector3(), _w = new THREE.Vector3(), _q = new THREE.Quaternion();
  const aimLocal = (root, dir) => { root.getWorldQuaternion(_q).invert(); _w.copy(dir).applyQuaternion(_q); return { az: Math.atan2(-_w.x, -_w.z), el: Math.asin(clamp(_w.y, -1, 1)) }; };
  let hp = { az: 0, el: 0.1 }, t = 0;
  const B = {
    group: g, flights,
    // a target: getPos() -> world Vector3 (or null when it is gone); onKill() when the round reaches it
    engage(getPos, onKill) { if (jobs.some(j => j.getPos === getPos)) return true; const L = U.lnch.find(L => L.msl.some(Boolean)); if (!L) return false; jobs.push({ getPos, onKill, L, t: 0 }); return true; },
    busy: () => jobs.length + flights.length,
    rounds: () => U.lnch.reduce((n, L) => n + L.msl.filter(Boolean).length, 0),
    update(dt) {
      t += dt;
      U.par.rot.rotation.y += dt * 2.1; U.cwar.rot.rotation.y += dt * 2.1;   // 20 rpm (real), both acquisition radars
      // HPIR: sector search, or on the first job's target
      const j0 = jobs[0] || (flights[0] && flights[0].job);
      let want = { az: Math.sin(t * 0.3) * 0.6, el: 0.12 };
      const tp = j0 && j0.getPos(); if (tp) { U.hpir.root.getWorldPosition(_v); want = aimLocal(U.hpir.root, _w.copy(tp).sub(_v).normalize()); }
      hp.az += clamp(angDiff(hp.az, want.az), -1.2 * dt, 1.2 * dt); hp.el += clamp(want.el - hp.el, -0.8 * dt, 0.8 * dt);
      U.hpir.az.rotation.y = hp.az; U.hpir.el.rotation.x = hp.el;
      // jobs: lay the launcher, then fire
      for (let i = jobs.length - 1; i >= 0; i--) {
        const J = jobs[i], L = J.L, p = J.getPos(); J.t += dt;
        if (!p) { jobs.splice(i, 1); continue; }
        L.root.getWorldPosition(_v); const a = aimLocal(L.root, _w.copy(p).sub(_v).normalize()); a.el = clamp(a.el + 0.1, 10 * D2R, 65 * D2R);
        L.azA += clamp(angDiff(L.azA, a.az), -1.0 * dt, 1.0 * dt); L.elA += clamp(a.el - L.elA, -0.7 * dt, 0.7 * dt);
        L.az.rotation.y = L.azA; L.el.rotation.x = L.elA;
        if (J.t > 1.2 && Math.abs(angDiff(L.azA, a.az)) < 0.05 && Math.abs(a.el - L.elA) < 0.05) { fire(J); jobs.splice(i, 1); }
      }
      // rounds in flight: pure pursuit to the target point (game), drawn by samfx
      for (let i = flights.length - 1; i >= 0; i--) {
        const F = flights[i], p = F.job.getPos(); F.age += dt;
        if (p) F.dir.lerp(_w.copy(p).sub(F.p).normalize(), Math.min(1, dt * 4)).normalize();
        F.spd = Math.min(HAWK.SPEED, F.spd + 900 * dt);
        F.p.addScaledVector(F.dir, F.spd * dt); F.vis.step(F.p, F.dir, F.spd, dt);
        const hit = p && F.p.distanceTo(p) < Math.max(40, F.spd * dt * 1.2);
        if (hit || !p || F.age > HAWK.TIMEOUT || F.p.y < host.ground(F.p.x, F.p.z)) {
          F.vis.end(hit ? 'hit' : F.p.y < host.ground(F.p.x, F.p.z) + 2 ? 'ground' : 'self', F.p); if (!F.vis.dead) fading.push(F.vis);
          if (hit) { host.fx && host.fx.flak && host.fx.flak(F.p.x, F.p.y, F.p.z); F.job.onKill && F.job.onKill(F.p); }
          flights.splice(i, 1);
        }
      }
      for (let i = fading.length - 1; i >= 0; i--) if (!fading[i].tick(dt)) fading.splice(i, 1);
      // reloads (timed), the rails back to the ready position when idle
      for (const L of U.lnch) {
        if (L.msl.some(m => !m)) { L.reloadT += dt; if (L.reloadT > HAWK.RELOAD) { L.reloadT = 0; const k = L.msl.findIndex(m => !m); const m = buildHawkMissile(); L.slots[k].add(m); L.msl[k] = m; } }
        if (!jobs.some(j => j.L === L)) { L.elA += clamp(12 * D2R - L.elA, -0.3 * dt, 0.3 * dt); L.el.rotation.x = L.elA; }
      }
    },
    dispose() { for (const F of flights) F.vis.dispose(); flights.length = 0; jobs.length = 0; for (const v of fading) v.dispose(); fading.length = 0; },
  };
  const fading = [];
  function fire(J) {
    const L = J.L, k = L.msl.findIndex(Boolean); if (k < 0) return;
    const m = L.msl[k]; L.msl[k] = null; L.reloadT = 0;
    m.updateMatrixWorld(true); const p = m.getWorldPosition(new THREE.Vector3()), q = m.getWorldQuaternion(new THREE.Quaternion());
    m.parent.remove(m); m.position.copy(p); m.quaternion.copy(q);
    const dir = new THREE.Vector3(0, 0, -1).applyQuaternion(q);
    const vis = createSamVisual(host.scene, host.fx, 'hawk', { body: m, ground: host.ground });
    vis.launch(p.clone().addScaledVector(dir, -2.6), dir, host.ground(p.x, p.z));
    if (host.sfx && host.sfx.ctx && host.hear) { const k2 = host.hear(p.x, p.y, p.z, 1500); if (k2 > 0.05) host.sfx.boom(0.2 * k2); }
    flights.push({ p: p.clone(), dir, spd: 60, age: 0, vis, job: J });
  }
  return B;
}
