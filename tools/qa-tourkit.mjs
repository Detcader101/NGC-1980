// qa-tourkit.mjs - shared helpers for the QA clipping / placement tour (scenes/qa_tour_a.mjs ship side,
// scenes/qa_tour_b.mjs land side, scenes/qa_tour_c.mjs VR). Test-only; never imported by the game.
//
// In the page, window.__Q (installed by install(h)):
//   cam(u, p, t)      a scripted camera: p (eye) and t (look-at) in the frame u, u = { p: Vector3, yaw } (a ship / unit),
//                     a craft def (its frame()), a { x, y, z, yaw } or a function returning one of those (re-read every
//                     frame, so a moving host is followed). Local frame: x right, y up, -z forward (the craft convention;
//                     for the ALBATROSS -z is the bow).
//   camObj(o, p, t)   the same in an Object3D's own frame (o.localToWorld): a cockpit group, a unit's model group.
//   off()             the game's camera again.
//   hold(yaw, pitch)  hold the head (G.head and the active craft's head) there every 5 ms; hold(null) releases.
//   front(D)          the FRONT CHECK of qa_ship.mjs: a 9 x 7 fan of rays from the rendering camera; { persons, near }.
//   gap(o)            the clearance probe: the lowest visible mesh point of an Object3D (precise world AABBs) against the
//                     floor the game finds under it (GR.floor: deck, ground, road): { minY, floor, gap, name, x, z }.
//                     gap > 0.15 = floating, gap < -0.15 = sunk in; wheels and skids should read about 0.
//   frameOf(u)        the { x, y, z, yaw } the camera uses (for logging).
export const HOOK = `(() => {
  const G = __G, T = G.THREE, r = G.renderer, orig = r.render.bind(r), a = new T.Vector3(), b = new T.Vector3();
  const frameOf = u => { if (typeof u === 'function') u = u(); if (!u) return null; if (u.p && u.yaw !== undefined && u.p.x !== undefined) return { x: u.p.x, y: u.p.y, z: u.p.z, yaw: u.yaw }; if (typeof u.frame === 'function') return u.frame({ x: 0, y: 0, z: 0, yaw: 0 }); return u; };
  const W = (f, l, out) => { const c = Math.cos(f.yaw), s = Math.sin(f.yaw); return out.set(f.x + l[0] * c + l[2] * s, f.y + l[1], f.z - l[0] * s + l[2] * c); };
  r.render = (sc, cam) => {
    const C = window.__cam;
    if (C && cam.isPerspectiveCamera && !cam.isArrayCamera) {
      let ok = false;
      if (C.obj) { C.obj.updateMatrixWorld(true); a.set(C.p[0], C.p[1], C.p[2]); C.obj.localToWorld(a); b.set(C.t[0], C.t[1], C.t[2]); C.obj.localToWorld(b); ok = true; }
      else { const f = frameOf(C.u); if (f) { W(f, C.p, a); W(f, C.t, b); ok = true; } }
      if (ok) { cam.position.copy(a); cam.up.set(0, 1, 0); cam.lookAt(b); cam.updateMatrixWorld(); }
    }
    if (sc.isScene && (!window.__sc || sc === window.__sc || sc.children.length >= window.__sc.children.length)) { window.__sc = sc; window.__rc = cam; }
    orig(sc, cam); };
  const PERSON = /deckcrew|crew-fig|soldier|rider|pilot|marine|figure|man\\b|sailor|crew|gunner|squad|trooper|jumper|helmsman|officer|tanker/i;
  window.__Q = {
    cam: (u, p, t) => { window.__cam = { u, p, t }; return 1; },
    camObj: (obj, p, t) => { window.__cam = { obj, p, t }; return 1; },
    off: () => (window.__cam = null, 1),
    frameOf,
    hold: (yaw, pitch = 0) => {
      window.__hy = yaw === null || yaw === undefined ? null : [yaw, pitch];
      if (!window.__hyI) window.__hyI = setInterval(() => { if (!window.__hy) return; G.head.yaw = __hy[0]; G.head.pitch = __hy[1]; const A = G.crafts.active; if (A && A.head && typeof A.head === 'object') { A.head.yaw = __hy[0]; A.head.pitch = __hy[1]; } if (A && 'holdLook' in A) A.holdLook = true; }, 5);
      if (window.__hy) { G.head.yaw = __hy[0]; G.head.pitch = __hy[1]; }
      return 1; },
    front: (D = 0.8) => {
      const cam = window.__rc, sc = window.__sc; if (!cam || !sc) return { err: 'no camera' };
      cam.updateMatrixWorld(); sc.updateMatrixWorld();
      const q = cam.getWorldQuaternion(new T.Quaternion()), o = cam.getWorldPosition(new T.Vector3());
      const meshes = [];
      (function walk(ob, chain) { if (!ob.visible) return; const c = [ob.name || ob.type, ...chain].slice(0, 4); if (ob.isMesh && !ob.isSprite) { if (ob.isInstancedMesh) ob.boundingSphere = null; meshes.push([ob, c.join('<')]); } for (const k of ob.children) walk(k, c); })(sc, []);
      const out = {}, persons = [], hits = [], rc = new T.Raycaster(); rc.near = 0; rc.far = D; rc.camera = cam;
      for (let i = -4; i <= 4; i++) for (let j = -3; j <= 3; j++) {
        rc.set(o, new T.Vector3(i * 0.11, j * 0.11, -1).normalize().applyQuaternion(q));
        for (const [m, k] of meshes) { hits.length = 0; try { m.raycast(rc, hits); } catch (e) { continue; }
          for (const x of hits) { if (x.distance > D) continue; out[k] = Math.min(out[k] ?? 9, +x.distance.toFixed(2)); if (PERSON.test(k) && !persons.includes(k)) persons.push(k); } }
      }
      return { persons, near: out };
    },
    // the first visible Object3D in the rendered scene whose name matches (the armour crafts keep their model private)
    find: (re, near) => { const sc = window.__sc; if (!sc) return null; let out = null, bd = 1e9; const p = new T.Vector3();
      sc.traverse(o => { if (!o.visible || !re.test(o.name || '')) return; if (!near) { if (!out) out = o; return; } o.getWorldPosition(p); const d = Math.hypot(p.x - near.x, p.z - near.z); if (d < bd) { bd = d; out = o; } });
      return out; },
    gap: (obj) => {
      if (typeof obj === 'string') obj = __Q.find(new RegExp(obj));
      if (!obj) return null; obj.updateMatrixWorld(true); let best = null; const box = new T.Box3();
      obj.traverse(m => { if (!m.isMesh || !m.visible || m.isSprite || m.isInstancedMesh) return; for (let p = m.parent; p; p = p.parent) if (!p.visible) return;
        try { box.setFromObject(m, true); } catch (e) { return; } if (!isFinite(box.min.y) || box.isEmpty()) return;
        if (!best || box.min.y < best.minY) best = { minY: +box.min.y.toFixed(3), x: (box.min.x + box.max.x) / 2, z: (box.min.z + box.max.z) / 2, name: m.name || (m.parent && m.parent.name) || m.type }; });
      if (!best) return null;
      let f = G.GR.floor(best.x, best.z, best.minY + 1.5, 0.6); if (f === Infinity) f = G.groundY(best.x, best.z);
      best.floor = +f.toFixed(3); best.gap = +(best.minY - f).toFixed(3); best.x = +best.x.toFixed(2); best.z = +best.z.toFixed(2); return best;
    },
  };
  return 1; })()`;

export async function install(h) { await h.eval(HOOK); }

/** first-person spot: settle, shoot, log everything within 1.6 m, expect no person within 0.8 m of the eye */
export async function fp(h, name, { ms = 900, clear = true } = {}) {
  await h.wait(ms); await h.shot(name);
  await h.eval('__Q.front(1.6).persons', name + ' (persons within 1.6 m)');
  const r = await h.eval('__Q.front()', name);
  if (clear) await h.expect('__Q.front().persons.length === 0', `${name}: no person within 0.8 m of the eye`);
  return r;
}
/** a scripted camera in frame uExpr (a JS expression for __Q.cam's u), shot, camera left in place */
export async function cam(h, name, uExpr, p, t, ms = 1200) {
  await h.eval(`__Q.cam(${uExpr}, ${JSON.stringify(p)}, ${JSON.stringify(t)})`); await h.wait(ms); await h.shot(name);
}
export async function camObj(h, name, objExpr, p, t, ms = 1200) {
  await h.eval(`__Q.camObj(${objExpr}, ${JSON.stringify(p)}, ${JSON.stringify(t)})`); await h.wait(ms); await h.shot(name);
}
export const off = h => h.eval('__Q.off()');
export async function look(h, yaw, pitch = 0, ms = 600) { await h.eval(`__Q.hold(${yaw}, ${pitch})`); await h.wait(ms); }
export const unhold = h => h.eval('__Q.hold(null)');
/** the clearance probe on an Object3D expression; logged, and flagged when more than tol off the floor */
export async function gap(h, label, objExpr, tol = 0.2) {
  const g = await h.eval(`__Q.gap(${objExpr})`, label + ' (lowest point vs floor)');
  if (g && typeof g.gap === 'number') await h.expect(`Math.abs((__Q.gap(${objExpr}) || { gap: 0 }).gap) <= ${tol}`, `${label}: lowest point within ${tol} m of the floor (floating / sunk check)`);
  return g;
}
export const parts = (all) => { const p = (process.env.QA_PART || all).split(','); return k => p.includes(k) || p.includes('all'); };
/** QA_FROM=<shot name>: a part's spot loop skips the spots before that name (resuming an interrupted run) */
export const from = () => { let on = !process.env.QA_FROM; return name => on || (on = name === process.env.QA_FROM); };
