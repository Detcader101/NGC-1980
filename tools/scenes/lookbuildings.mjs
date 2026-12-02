// ngc/look-buildings-2: the buildings as the player sees them, in the game. On foot in the home island's village street
// and at a facade, on foot at the home base HQ (the user's view) and at its sandbags, the Huey chase camera 200 m and
// 60 m over the village, on foot at WESTGATE (tower, base ops, the maintenance hangar, the fire station and the
// transient revetments, base supply, the main gate), then into a village house through its front door (the room behind
// the new facade must line up with it). Frame budgets (PERF-BUDGETS.md: 1500 draws, 4 M triangles) are checked at the
// street, the HQ and the ramp. The Hornet 1200 m view comes from the benchmark: BENCH_Q='bench=quick'
// BENCH_VIEWS=jet1200,huey200,foot-home,foot-village node snap.mjs scenes/perfbench.mjs
//   from tools/:  CHROME_PATH=/home/jayjay/.cache/chs/chrome.sh node snap.mjs scenes/lookbuildings.mjs
//   RK=0 for the classic build (query ?rk=0): the same views, the old boxes
const RK = process.env.RK;
export default {
  name: 'lookbuildings' + (RK !== undefined ? '-rk' + RK : ''),
  query: '?debug&auto&kb&peace&res=0.5&chase' + (RK !== undefined ? '&rk=' + RK : ''),
  run: async h => {
    await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && window.__WORLD && window.__AIRBASE && window.__SOLID", 40000);
    await h.eval('(__G.G.bench = true, 1)');
    const budget = async label => {
      await h.eval('(__G.renderer.info.autoReset = false, __G.renderer.info.reset(), window.__f0 = __G.renderer.info.render.frame, 1)'); await h.wait(300);
      await h.eval(`(() => { const i = __G.renderer.info.render, n = Math.max(1, i.frame - __f0); window.__B = { what: '${label}', frames: n, calls: Math.round(i.calls / n), tris: Math.round(i.triangles / n), fps: document.getElementById('dbg').textContent }; __G.renderer.info.autoReset = true; return __B; })()`);
      await h.expect('__B.calls < 1500 && __B.tris < 4e6', 'frame budget at ' + label);
    };
    const foot = (x, y, z, yaw, pitch = 0) => h.eval(`(() => { const ok = __G.foot.spawnAt({ x: ${x}, y: ${y}, z: ${z}, yaw: ${yaw} }); __G.marine.aim(${yaw}, ${pitch}); return ok; })()`);
    // ---- the home village: a front door spot (chunkgen dyn.doors: 1.6 m out from the facade, facing it with yaw)
    const D = await h.eval(`(() => { const e = __WORLD.zone.find(e => e.I.name === 'HOME ISLAND'); const bld = e.items.filter(i => i.t === 'house' || i.t === 'terrace' || i.t === 'cottage');
      const cx = bld.reduce((s, b) => s + b.x, 0) / bld.length, cz = bld.reduce((s, b) => s + b.z, 0) / bld.length;
      const it = bld.filter(b => b.t !== 'cottage').sort((a, b) => Math.hypot(a.x - cx, a.z - cz) - Math.hypot(b.x - cx, b.z - cz))[0];
      const c = Math.cos(it.yaw), s = Math.sin(it.yaw), v = it.d / 2 + 1.6; window.__V = { x: it.x, z: it.z, y: it.y, yaw: it.yaw, t: it.t, fx: s, fz: c, dx: it.x + s * v, dz: it.z + c * v, cx, cz, n: bld.length }; return __V; })()`);
    // ---- the Huey chase camera over the village, 200 m then 60 m (the game starts in the Huey; on foot after this)
    const hover = (x, z, agl, yaw) => h.eval(`(() => { const G = __G, y = Math.max(G.groundY(${x}, ${z}), 0) + ${agl}; G.H.reset(new G.THREE.Vector3(${x}, y, ${z}), ${yaw}, false, 1); G.HI.setCollective(0.45);
      clearInterval(window.__hold); const ty = y; window.__hold = setInterval(() => { const H = G.H; if (!H.pos) return; const err = ty - H.pos.y; G.HI.setCollective(Math.max(0.2, Math.min(0.7, 0.45 + err * 0.02 - H.vel.y * 0.04))); }, 50); return Math.round(y); })()`);
    const face = (x, z, tx, tz) => Math.atan2(-(tx - x), -(tz - z));
    await hover(D.cx + 140, D.cz + 150, 200, face(D.cx + 140, D.cz + 150, D.cx, D.cz)); await h.wait(3000);
    await h.shot('huey-chase-200m-village'); await h.notblank(); await budget('Huey 200 m');
    await h.eval(`(() => { const G = __G, y = G.groundY(__V.cx + 20, __V.cz + 20) + 0.3; G.foot.spawnAt({ x: __V.cx + 20, y, z: __V.cz + 20, yaw: 0 }); return G.crafts.control('foot', 0, 'command'); })()`);
    await h.expect("__G.G.craft === 'foot' && __G.foot.exists", 'on foot for the ground views');
    // ---- the village street on foot
    await foot(D.dx + D.fx * 7, D.y + 0.3, D.dz + D.fz * 7, D.yaw); await h.wait(1500);
    await h.shot('village-facade-foot'); await h.notblank(); await budget('village street');
    await h.eval(`(__G.marine.aim(__V.yaw + Math.PI / 2, 0.02), 1)`); await h.wait(700); await h.shot('village-street-foot');
    await foot(D.dx + D.fx * 2.6, D.y + 0.3, D.dz + D.fz * 2.6, D.yaw, 0.12); await h.wait(700); await h.shot('village-door-close');
    // ---- the home base HQ: the user's view, then the sandbags at the door
    const S = await h.eval(`(() => { const I = __G.ISLANDS.find(I => I.name === 'HOME ISLAND') || __G.ISLANDS[0], s = I.structs.find(s => s.kind === 'hq'); const ang = Math.atan2(s.z - I.z, s.x - I.x) + 3.3;
      window.__S = { x: s.x, z: s.z, y: s.mesh ? s.mesh.position.y : __G.terrainH(s.x, s.z), yaw: s.mesh ? s.mesh.rotation.y : 0, ex: s.x + Math.cos(ang) * 28, ez: s.z + Math.sin(ang) * 28 }; return __S; })()`);
    await foot(S.ex, await h.eval(`__G.terrainH(${S.ex}, ${S.ez}) + 0.3`), S.ez, Math.atan2(S.ex - S.x, S.ez - S.z)); await h.wait(1500);
    await h.shot('home-hq-foot'); await h.notblank(); await budget('home HQ');
    { const fx = Math.sin(S.yaw), fz = Math.cos(S.yaw), x = S.x + fx * 13 - fz * 3, z = S.z + fz * 13 + fx * 3;   // the site's front is local +z
      await foot(x, await h.eval(`__G.terrainH(${x}, ${z}) + 0.3`), z, Math.atan2(x - (S.x + fx * 6), z - (S.z + fz * 6)), 0.05); await h.wait(700); await h.shot('home-hq-door-bags'); }
    // ---- WESTGATE on foot: (u, v) in the base frame, looking at a building
    const W = async (name, u, v, tu, tv, pitch = 0.05) => {
      const P = await h.eval(`(() => { const L = __AIRBASE.AIRBASE, p = L.toW(${u}, ${v}), t = L.toW(${tu}, ${tv}); return { x: p[0], z: p[1], y: L.E, tx: t[0], tz: t[1] }; })()`);
      const ok = await foot(P.x, P.y + 0.3, P.z, Math.atan2(P.x - P.tx, P.z - P.tz), pitch); await h.wait(name === 'westgate-tower' ? 4000 : 800);
      await h.shot(name); return ok;
    };
    await W('westgate-tower', -170, 500, -170, 538, 0.18); await h.notblank(); await budget('WESTGATE ramp');
    await W('westgate-hangar', -700, 470, -700, 562, 0.1);
    await W('westgate-fire-revetments', 95, 508, 40, 548, 0.05);
    await W('westgate-revetment-close', 140, 516, 140, 535, 0.05);
    await W('westgate-gate', -150, 690, -150, 712, 0.04);
    // ---- into a village house: the front door (the room behind the new facade), open it, walk in, look round
    const ok = await h.eval(`(() => { const p = __V, R = __SOLID.roomsNear(p.cx, p.cz, 700).filter(r => r.it.t === 'house' && r.it.floors === 2).sort((a, b) => Math.hypot(a.it.x - p.cx, a.it.z - p.cz) - Math.hypot(b.it.x - p.cx, b.it.z - p.cz))[0]; if (!R) return null;
      const it = R.it, d = R.P.doors.find(d => d.out), c = Math.cos(it.yaw), s = Math.sin(it.yaw), v = d.v + 1.6;
      window.__H = { it, d, key: R.P.key + '#' + d.id, out: () => { const W = __G.foot.W, dx = W.x - it.x, dz = W.z - it.z; return +(s * dx + c * dz).toFixed(2); } };
      __G.foot.spawnAt({ x: it.x + c * d.u + s * v, y: it.y + 0.3, z: it.z - s * d.u + c * v, yaw: it.yaw }); __G.marine.aim(it.yaw, 0); return { t: it.t, x: it.x, z: it.z, door: d.u }; })()`);
    await h.expect('!!window.__H', 'a two-storey house with a front door near the village');
    if (ok) {
      await h.wait(1200); await h.shot('house-front-door');
      await h.key('tap', 'KeyF'); await h.waitFor("__DOORS.get(__H.key).a > 0.99", 25000); await h.wait(600);
      await h.shot('house-door-open'); await h.notblank();
      await h.key('down', 'KeyW'); await h.waitFor('__H.out() < __H.d.v - 1.2', 20000); await h.key('up', 'KeyW');
      await h.expect('__H.out() < __H.d.v - 1', 'in the hall through the new facade');
      await h.eval('(__G.marine.aim(__H.it.yaw + 0.9, -0.15), 1)'); await h.wait(600); await h.shot('house-living-room');
      await h.eval('(__G.marine.aim(__H.it.yaw - 2.4, -0.1), 1)'); await h.wait(600); await h.shot('house-inside-looking-back'); await h.notblank();
      await h.expect("__G.G.craft === 'foot' && __G.foot.alive", 'still on foot inside');
    }
    await h.eval('(clearInterval(window.__hold), 1)');
    await h.eval(`({ village: __V.n })`);
  },
};
