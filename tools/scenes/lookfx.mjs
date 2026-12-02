// LOOK-FX (ngc/look-fx): fire, smoke, explosions, tracers and muzzle flashes from every player view, with the pixel
// checks that matter.   RK=all node snap.mjs scenes/lookfx.mjs      (RK=0 classic; VIEWS=tank,sam,... a subset)
// Views (camera set at render time, looksea.mjs pattern; the Huey is held over the shot point so the terrain streams):
//   tank    a 105 mm hit on an M60 at 50 m, on foot                    sam     a SAM warhead 200 m ahead of a cockpit at 3000 m
//   bomb    a Mk 82 from 1200 m (the Hornet's run-in)                   wreck   a burning wreck from the Huey at 200 m, the sun to the right
//   column  the same wreck's smoke column from 2 km                     doorgun the Huey's door gun firing (tracers, muzzle flash)
//   ship    a shell hit on the water from the carrier deck              busy    a fight's worth of effects: draw calls and live particles
// Checks: the fireball's brightest pixel is above the post's bloom threshold (0.8 linear = 231 sRGB); the smoke column
// is lit on the sun side (right half brighter than the left); the column reads from 2 km (darker than the sky beside it).
// Runs on the base too (fx.hit falls back to fx.explode), so before / after pairs come from the same scene.
const RK = process.env.RK ?? 'all';
const VIEWS = (process.env.VIEWS || 'all').split(',');
const want = v => VIEWS.includes('all') || VIEWS.includes(v);
const tag = RK.replace(/[^\w]+/g, '_');
export default { name: 'lookfx-' + tag, seed: 1980, query: `?debug&auto&kb&peace&chase&res=0.6&nofog&rk=${RK}`, run: async h => {
  await h.waitFor("window.__G && __G.G.state==='play'", 60000);
  await h.eval('(__G.G.bench=true,1)');
  await h.eval(`(() => {
    const g = __G, r = g.renderer, orig = r.render.bind(r), T = g.THREE, a = new T.Vector3(), b = new T.Vector3();
    window.__grab = []; window.__grabReq = 0;   // __grabReq = frames to keep; __box reads the max over them (headless frames are seconds apart)
    r.render = (sc, cam) => { const C = window.__cam; if (C && cam === g.zCam) { a.set(...C.wp); b.set(...C.wt); cam.position.copy(a); cam.up.set(0, 1, 0); cam.lookAt(b); cam.updateMatrixWorld(); } orig(sc, cam);
      if (window.__grabReq > 0 && r.getRenderTarget() === null) { const gl = r.getContext(), w = gl.drawingBufferWidth, hh = gl.drawingBufferHeight, d = new Uint8Array(w * hh * 4);
        gl.readPixels(0, 0, w, hh, gl.RGBA, gl.UNSIGNED_BYTE, d); window.__grab.push({ w, h: hh, d }); window.__grabReq--; } };
    clearInterval(window.__hold);
    // hold the Huey over the camera point (the terrain streams there); the camera itself is set at render time
    window.__shotAt = (wp, wt) => { window.__cam = { wp, wt }; const H = g.H, y = Math.max(wp[1] + 40, g.groundY(wp[0], wp[2]) + 30); H.reset(new T.Vector3(wp[0], y, wp[2]), 0, false, 1);
      clearInterval(window.__hold); let prev = -1; window.__hold = setInterval(() => { if (g.war.time === prev) return; prev = g.war.time; H.pos.set(wp[0], y, wp[2]); H.vel.set(0, 0, 0); g.HI.setCollective(.47); }, 16); };
    window.__sunDir = () => g.sealife.bedMesh.parent.children.find(o => o.isDirectionalLight).position.clone().normalize();
    // a flat land point 150-500 m from the home base: ground 4 m+ up, level within 1.5 m over 12 m
    window.__land = (() => { const B = g.HOME_B; for (let r = 150; r < 500; r += 8) for (let k = 0; k < 24; k++) { const an = k * .2618, x = B.x + Math.cos(an) * r, z = B.z + Math.sin(an) * r, gy = g.terrainH(x, z);
      if (gy > 4 && Math.abs(g.terrainH(x + 12, z) - gy) < 1.5 && Math.abs(g.terrainH(x, z + 12) - gy) < 1.5 && Math.abs(g.terrainH(x - 12, z) - gy) < 1.5) return [x, gy, z]; } return [B.x + 200, g.terrainH(B.x + 200, B.z), B.z]; })();
    // open water 30 m+ deep
    window.__open = (() => { const I = g.ISLANDS[0]; for (let r = I.r * 2; r < 3000; r += 60) for (let k = 0; k < 24; k++) { const an = k / 24 * 6.283, x = I.x + Math.cos(an) * r, z = I.z + Math.sin(an) * r;
      if (g.terrainH(x, z) < -30) return [x, z]; } return [I.x - 1500, I.z - 1500]; })();
    window.__proj = (p) => { const cam = g.zCam, v = new T.Vector3(...p).project(cam); return { x: (v.x + 1) / 2, y: (1 - v.y) / 2, z: v.z }; };
    // pixel stats of a box (fractions of the frame): max red / luma, mean luma; the frame is read back flipped (gl rows bottom-up)
    window.__box = (x0, y0, x1, y1) => { const Gs = window.__grab; if (!Gs.length) return null; let maxR = 0, maxL = 0, mean = 0, n = 0, maxRB = 0;
      for (const G of Gs) { const { w, h, d } = G; let sum = 0; n = 0;
        for (let y = Math.max(0, Math.floor(h * y0)); y < Math.min(h, Math.floor(h * y1)); y++) for (let x = Math.max(0, Math.floor(w * x0)); x < Math.min(w, Math.floor(w * x1)); x++) { const i = ((h - 1 - y) * w + x) * 4, l = .299 * d[i] + .587 * d[i + 1] + .114 * d[i + 2];
          if (d[i] > maxR) maxR = d[i]; if (l > maxL) maxL = l; if (d[i] - d[i + 2] > maxRB) maxRB = d[i] - d[i + 2]; sum += l; n++; }
        mean = sum / Math.max(1, n); }
      return { maxR, maxRB, maxL: +maxL.toFixed(1), mean: +mean.toFixed(1), n, frames: Gs.length }; };
    window.__hit = (kind, x, y, z, o) => { const fx = g.fx; if (fx.hit) return fx.hit(kind, x, y, z, o); const P = { m16: [0.25, {}], shell105: [2.4, { debris: 5, crater: 3 }], mk82: [2.8, { debris: 8, crater: 3.6, fire: 20 }], sam: [2.2, { debris: 3 }], fuel: [2.6, { fire: 120 }], wreck: [1.6, { fire: 70, debris: 10 }] }[kind] || [1, {}];
      return fx.explode(x, y, z, P[0], { ...P[1], ...(o || {}) }); };
    // one whole frame's draw calls / triangles (every pass: world, shadows, post) + the live particle counts
    window.__counts = () => new Promise(res => { const I = r.info; I.autoReset = false; requestAnimationFrame(() => { I.reset(); requestAnimationFrame(() => requestAnimationFrame(() => { const out = { calls: I.render.calls, tris: I.render.triangles, add: g.fx.add.n, mix: g.fx.mix.n, streaks: g.fx.streaks ? g.fx.streaks.n : 0, casings: g.fx.casings ? g.fx.casings.mesh.count : 0, debris: g.fx.debris.mesh.count, emitters: g.fx.emitters.length, gpuFires: g.fx.emitters.filter(e => e.rk).length }; I.autoReset = true; res(out); })); }); });
    return 1; })()`);
  await h.eval('({ land: window.__land, open: window.__open, sun: window.__sunDir().toArray() })', 'points');
  const grab = async (frames = 3) => { await h.eval(`(window.__grab = [], window.__grabReq = ${frames}, 1)`); await h.wait(60 * frames); await h.waitFor('window.__grabReq <= 0', 20000); };
  const L = await h.eval('window.__land'), S = await h.eval('window.__sunDir().toArray()');
  const sx = S[0], sz = S[2], sl = Math.hypot(sx, sz) || 1, dx = sz / sl, dz = -sx / sl;   // view direction with the sun to the camera's right

  // ---- tank: a 105 mm hit on an M60 at 50 m on foot (eye 1.7 m)
  if (want('tank')) {
    const o = await h.eval(`(() => { const s = __G.GR.motorPool(__G.HOME_B.isl, 4.6); if (!s) return null; __G.m60C.spawnAt({ ...s, state: 'hot' }); const o = []; __G.m60C.fm.origin(o); return o; })()`, 'M60 spawned');
    const t = o || [L[0], L[1], L[2]];
    await h.eval(`__shotAt([${t[0] + dx * 50}, ${t[1] + 1.7}, ${t[2] + dz * 50}], [${t[0]}, ${t[1] + 1.5}, ${t[2]}])`);
    await h.wait(2500); await h.shot('tank-before-hit');
    await h.eval(`__hit('shell105', ${t[0]}, ${t[1] + 1.6}, ${t[2]})`);
    await h.wait(150); await grab(); await h.shot('tank-hit-flash');
    const c = await h.eval('__proj([' + t.join(',') + '])');
    const box = await h.eval(`__box(${c.x - 0.12}, ${c.y - 0.25}, ${c.x + 0.12}, ${c.y + 0.05})`, 'fireball box');
    await h.expect(`${box && box.maxR} >= 231`, 'tank hit: the fireball\'s brightest pixel is above the bloom threshold (231 sRGB)');
    await h.wait(1200); await h.shot('tank-hit-fireball');
    await h.wait(4000); await h.shot('tank-hit-smoke');
    await h.eval('__counts()', 'tank counts');
  }
  // ---- sam: a warhead 200 m ahead of the cockpit at 3000 m over open water
  if (want('sam')) {
    const O = await h.eval('window.__open');
    const p = [O[0], 3000, O[1]], t = [O[0] + 200, 3000 + 10, O[1]];
    await h.eval(`__shotAt([${p}], [${t}])`); await h.wait(1500);
    await h.eval(`__hit('sam', ${t[0]}, ${t[1]}, ${t[2]})`);
    await h.wait(120); await grab(); await h.shot('sam-flash');
    const box = await h.eval('__box(0.35, 0.3, 0.65, 0.7)', 'burst box');
    await h.expect(`${box && box.maxR} >= 231`, 'sam burst: the flash is above the bloom threshold');
    await h.wait(900); await h.shot('sam-cloud');
    await h.wait(2500); await h.shot('sam-hanging');
  }
  // ---- bomb: a Mk 82 from 1200 m
  if (want('bomb')) {
    const p = [L[0] - dx * 900, L[1] + 1200, L[2] - dz * 900];
    await h.eval(`__shotAt([${p}], [${L[0]}, ${L[1]}, ${L[2]}])`); await h.wait(2500);
    await h.shot('bomb-run-in');
    await h.eval(`__hit('mk82', ${L[0]}, ${L[1] + 0.5}, ${L[2]})`);
    await h.wait(200); await grab(); await h.shot('bomb-fireball');
    const c = await h.eval('__proj([' + L.join(',') + '])');
    const box = await h.eval(`__box(${c.x - 0.1}, ${c.y - 0.1}, ${c.x + 0.1}, ${c.y + 0.1})`, 'bomb box');
    // through 1.5 km of the sky's haze a display-referred fireball cannot reach the bloom threshold (rkAerial puts the sky in
    // front of it); what matters from the Hornet is that it reads: a hot (R - B >= 60) pixel at the aim point, or a blooming one
    await h.expect(`${box && box.maxR} >= 231 || ${box && box.maxRB} >= 60`, 'Mk 82 from 1200 m: a hot orange (R - B >= 60) or blooming pixel at the aim point');
    await h.wait(2500); await h.shot('bomb-smoke');
    await h.wait(6000); await h.shot('bomb-dust-settled');
  }
  // ---- wreck: a burning vehicle wreck from the Huey at 200 m (60 m up), the sun to the camera's right
  const W = [L[0] + 60, 0, L[2] + 60]; W[1] = await h.eval(`__G.terrainH(${W[0]}, ${W[2]})`);
  if (want('wreck') || want('column')) {
    await h.eval(`__hit('wreck', ${W[0]}, ${W[1] + 1}, ${W[2]})`);
    if (want('wreck')) {
      const p = [W[0] - dx * 190, W[1] + 60, W[2] - dz * 190];
      await h.eval(`__shotAt([${p}], [${W[0]}, ${W[1] + 12}, ${W[2]}])`);
      await h.wait(6000); await grab(); await h.shot('wreck-huey200');
      const c = await h.eval('__proj([' + W.join(',') + '])');
      const fire = await h.eval(`__box(${c.x - 0.04}, ${c.y - 0.06}, ${c.x + 0.04}, ${c.y + 0.03})`, 'fire box');
      await h.expect(`${fire && fire.maxR} >= 231`, 'wreck fire: the hot core is above the bloom threshold');
      await h.wait(14000); await h.shot('wreck-huey200-later');
      // the lighting itself: one big static grey puff 40 m ahead of the eye against the sky (the sun is to the camera's right):
      // its right half must be brighter than its left half. (The column's halves are not comparable: the wind blows it to one side.)
      const q = [p[0] + dx * 40, p[1] + 14, p[2] + dz * 40];
      // (three puffs on one point for opacity; life 6 s and read at 1.5 s: past the pool's fade-in, before the fade-out)
      await h.eval(`(() => { for (let i = 0; i < 3; i++) __G.fx.mix.spawn(${q[0]}, ${q[1]}, ${q[2]}, 0, 0, 0, 6, 18, 18, .35, .35, .35, 1, 0, 0, 0); return 1; })()`);
      await h.eval(`__shotAt([${p}], [${q[0]}, ${q[1]}, ${q[2]}])`); await h.wait(1500); await grab(); await h.shot('lit-puff');
      // (an 18 m puff at 40 m is ~0.2 of the frame width at the drawing-buffer size the readback sees: boxes inside its halves)
      const pl = await h.eval(`__box(0.44, 0.46, 0.49, 0.54)`, 'puff left (shadow side)'), pr = await h.eval(`__box(0.51, 0.46, 0.56, 0.54)`, 'puff right (sun side)');
      await h.expect(`${pr && pr.mean} > ${pl && pl.mean} + 8`, 'lit smoke: the sun side of a puff is brighter than its shadow side (by 8+ luma)');
    }
    if (want('column')) {
      const p = [W[0] - dx * 2000, W[1] + 300, W[2] - dz * 2000];
      await h.eval(`__shotAt([${p}], [${W[0]}, ${W[1] + 60}, ${W[2]}])`);
      await h.wait(5000); await grab(); await h.shot('column-2km');
      const c = await h.eval('__proj([' + W[0] + ',' + (W[1] + 80) + ',' + W[2] + '])');
      const col = await h.eval(`__box(${c.x - 0.03}, ${c.y - 0.06}, ${c.x + 0.03}, ${c.y + 0.03})`, 'column at 2 km');
      const sky = await h.eval(`__box(${c.x + 0.12}, ${c.y - 0.06}, ${c.x + 0.18}, ${c.y + 0.03})`, 'sky / land beside it');
      await h.expect(`${col && col.mean} < ${sky && sky.mean} - 4`, 'column: the smoke reads darker than the air beside it from 2 km');
    }
  }
  // ---- doorgun: the Huey's door gun firing from 150 m, seen from the cabin door (the camera at the gunner's eye)
  if (want('doorgun')) {
    const p = [L[0] - dx * 220, L[1] + 150, L[2] - dz * 220];
    await h.eval(`__shotAt([${p[0]}, ${p[1]}, ${p[2]}], [${L[0]}, ${L[1]}, ${L[2]}])`); await h.wait(1500);
    // 7 rounds / s from a muzzle 1.2 m right of the eye, aimed at the land point; the war's own rounds (tracers) + the muzzle flash hook
    await h.eval(`(() => { const T = __G.THREE, e = new T.Vector3(${p[0]}, ${p[1]}, ${p[2]}), t = new T.Vector3(${L[0]}, ${L[1]}, ${L[2]}), d = t.clone().sub(e).normalize(), right = d.clone().cross(new T.Vector3(0, 1, 0)).normalize();
      const m = e.clone().addScaledVector(right, 1.2).addScaledVector(d, 1.5).add(new T.Vector3(0, -0.4, 0)); window.__m = m.toArray();
      clearInterval(window.__gun); window.__gunN = 0; window.__gun = setInterval(() => { if (__G.G.state !== 'play') return; __gunN++; const v = d.clone().multiplyScalar(75).add(new T.Vector3((Math.random() - .5) * 2, (Math.random() - .5) * 2, (Math.random() - .5) * 2));
        __G.war.shoot('b', 1, m.x, m.y, m.z, v.x, v.y, v.z, 2.5); if (__G.fx.casing) __G.fx.casing(m.x, m.y - 0.3, m.z, right.x * 1.5 + (Math.random() - .5), 1 + Math.random(), right.z * 1.5 + (Math.random() - .5)); }, 140); return m.toArray(); })()`, 'muzzle');
    await h.wait(1500); await grab(); await h.shot('doorgun-firing');
    const c = await h.eval('__proj(window.__m)');
    const box = await h.eval(`__box(${Math.max(0, c.x - 0.15)}, ${Math.max(0, c.y - 0.15)}, ${Math.min(1, c.x + 0.3)}, ${Math.min(1, c.y + 0.3)})`, 'muzzle box');
    await h.expect(`${box && box.maxL} >= 180`, 'door gun: a bright tracer / muzzle flash pixel near the muzzle');
    await h.wait(1000); await h.shot('doorgun-firing-2');
    await h.eval('(clearInterval(window.__gun), window.__gunN)', 'rounds fired');
    await h.wait(2500); await h.shot('doorgun-impacts');
  }
  // ---- ship: a shell hit on the water 250 m off the carrier's deck
  if (want('ship')) {
    const c = await h.eval('(() => { const c = __G.war.carrier; return { x: c.p.x, y: c.p.y, z: c.p.z, yaw: c.yaw, deck: c.dims.DECK }; })()', 'carrier');
    const fx0 = -Math.sin(c.yaw), fz0 = -Math.cos(c.yaw), rx = Math.cos(c.yaw), rz = -Math.sin(c.yaw);
    // the eye on the port side of the flight deck (the island is to starboard), 30 m ahead of midships, looking out to port
    const ex = c.x + fx0 * 30 - rx * 10, ez = c.z + fz0 * 30 - rz * 10;
    const ey = await h.eval(`__G.war.deckAt(__G.war.carrier, ${ex}, ${ez}) + 1.7`, 'deck eye height');
    const eye = [ex, ey, ez], hit = [ex - rx * 250 + fx0 * 30, 0.5, ez - rz * 250 + fz0 * 30];
    await h.eval(`__shotAt([${eye}], [${hit}])`); await h.wait(2000);
    await h.shot('ship-deck-before');
    await h.eval(`__hit('shell105', ${hit[0]}, ${hit[1]}, ${hit[2]}, { oil: true })`);
    await h.wait(200); await grab(); await h.shot('ship-hit-flash');
    await h.wait(800); await h.shot('ship-hit-plume');
    await h.wait(3000); await h.shot('ship-hit-ring');
  }
  // ---- busy: a fight's worth of effects in one frame: draw calls, triangles and live particles
  if (want('busy')) {
    const p = [L[0] - dx * 160, L[1] + 70, L[2] - dz * 160];
    await h.eval(`__shotAt([${p}], [${L[0]}, ${L[1] + 5}, ${L[2]}])`); await h.wait(1500);
    await h.eval('__counts()', 'busy: before');
    await h.eval(`(() => { const fx = __G.fx, L = window.__land, T = __G.THREE; for (let i = 0; i < 10; i++) { const x = L[0] + (Math.random() - .5) * 120, z = L[2] + (Math.random() - .5) * 120; __hit(i % 3 ? 'shell105' : 'mk82', x, __G.terrainH(x, z) + 1, z); }
      for (let i = 0; i < 6; i++) { const x = L[0] + (Math.random() - .5) * 100, z = L[2] + (Math.random() - .5) * 100; fx.burn(x, __G.terrainH(x, z), z, 60, 1.2); }
      for (let i = 0; i < 80; i++) { const a = Math.random() * 6.283, d = new T.Vector3(Math.cos(a), -0.3, Math.sin(a)).normalize(); const x = L[0] + Math.cos(a + 3.14) * 80, z = L[2] + Math.sin(a + 3.14) * 80; __G.war.shoot('b', 1 + (i & 1), x, __G.terrainH(x, z) + 2, z, d.x * 75, d.y * 75, d.z * 75, 1.5); }
      return { streaksNow: fx.streaks ? fx.streaks.n : 0, mixNow: fx.mix.n, addNow: fx.add.n }; })()`, 'busy: spawned (live streaks at this instant)');
    await h.wait(250); await h.shot('busy-fight');
    await h.eval('__counts()', 'busy: 0.25 s after');
    await h.wait(1500); await h.shot('busy-fight-2');
    await h.eval('__counts()', 'busy: 1.75 s after');
    await h.eval(`new Promise(r => { const d = []; let l = performance.now(); const f = t => { d.push(t - l); l = t; if (d.length < 21) requestAnimationFrame(f); else { d.shift(); d.sort((a, b) => a - b); r({ meanMs: +(d.reduce((a, b) => a + b, 0) / d.length).toFixed(1), medianMs: +d[10].toFixed(1) }); } }; requestAnimationFrame(f); })`, 'busy frame time (SwiftShader, relative)');
  }
  await h.eval('(clearInterval(window.__hold), clearInterval(window.__gun), 1)');
} };
