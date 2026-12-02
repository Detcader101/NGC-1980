// (ngc/bugsweep-2) PROBE for wheeledgame's ford leg (gate run 2026-11-06_10-43-50: "forded (in and out again) and the
// engine ran on" false, the jeep at 4 km/h in 0.46 m of water on the shallows leg when the leg ended). The same ford
// finder and the same driver.js follower at 5 m/s, but every sample on the GAME clock (the scene's own track sampled
// every 400 ms of wall time and its leg ended after 260 samples = 104 s of wall time, whatever the frame rate), the
// terrain profile along the path, and the follower, pedals, gear, engine and water depth through the whole ford.
//   CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/bugsweep-ford.mjs --no-benchmark
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 160000);
  await h.eval(`(window.__WG = {
    P: () => __G.pool,
    st: V => { const S = V.sim, F = V.auto; return { t: +__G.war.time.toFixed(2), x: +S.pos[0].toFixed(1), y: +S.pos[1].toFixed(2), z: +S.pos[2].toFixed(1), kmh: +S.kmh.toFixed(1), gear: S.gear, rpm: Math.round(S.eng.rpm), run: S.eng.running, hl: !!S.eng.hydrolock, wet: +(S.eng.wet || 0).toFixed(2), thr: +V.inp.throttle.toFixed(2), brk: +V.inp.brake.toFixed(2), steer: +V.inp.steer.toFixed(2), hb: V.inp.handbrake, fi: F ? F.i : null, done: F ? F.done : null, depth: +S.depth.toFixed(2), ground: +__G.terrainH(S.pos[0], S.pos[2]).toFixed(2), surf: ['tarmac','wet','dirt','grass','sand','mud','deck','rock','snow'][S.wheels[0].surf], slip: +(S.slipMax || 0).toFixed(2), sink: S.wheels.map(W => +(W.sinkVis || 0).toFixed(2)), up: +S.up[1].toFixed(3) }; },
    put: (V, x, z, yaw) => V.spawnAt({ x, z, yaw }, { running: true }),
    near: (V, local) => { const d = __G.crafts.toWorld(V, local); return __G.foot.spawnAt({ x: d.x, y: V.sim.pos[1] + 0.4, z: d.z, yaw: d.yaw - Math.PI / 2 }); },
    hud: () => document.getElementById('alt').textContent,
    trk: [], ev: [],
    track: V => { __WG.trk = []; __WG.ev = []; __WG.t0 = __G.war.time; let last = -1; const S = V.sim; if (!S._fordHook) { const s0 = S.step; S._fordHook = true; S.step = (dt, c, env) => { const e = s0(dt, c, env); if (__WG.on) { for (const x of e) __WG.ev.push({ e: x.e, t: +__G.war.time.toFixed(1) }); if (__G.war.time - last >= 0.25) { last = __G.war.time; __WG.trk.push(__WG.st(V)); } } return e; }; } __WG.on = true; },
    gt: () => __G.war.time - (__WG.t0 ?? __G.war.time),
  }, 1)`);
  const P = '__WG.P()';
  await h.eval(`(() => { const V = ${P}.list.find(V => V.type === 'm151' && V.home && V.home.name === 'HOME ISLAND'); window.__M = V; return V.id; })()`, 'the player jeep');
  await h.key('tap', 'KeyY'); await h.wait(300); await h.eval('(__G.G.craft === "foot" ? (__WG.near(__M, __M.seats[0].door), 1) : 0)'); await h.wait(300); await h.key('tap', 'KeyY'); await h.wait(300);
  await h.expect('__G.G.craft === __M.id', 'in the jeep');
  // the shallows near the town past 4.9 km east, exactly as wheeledgame finds them
  await h.eval(`(() => { const S = __WORLD.net.settlementsNear(6200, 1300, 3200).filter(s => s.size !== 'hamlet' && Math.max(Math.abs(s.x), Math.abs(s.z)) > 4900).sort((a, b) => Math.hypot(a.x - 6200, a.z - 1300) - Math.hypot(b.x - 6200, b.z - 1300)), T = S[0];
    for (let r = 0; r < 3200; r += 400) for (let k = 0; k < 8; k++) __WORLD.roadAt(T.x + Math.cos(k / 8 * 6.283) * r, T.z + Math.sin(k / 8 * 6.283) * r);
    const fd = []; for (let r = 100; r < 4000 && fd.length < 6; r += 25) for (let k = 0; k < 48 && fd.length < 6; k++) { const x = T.x + Math.cos(k / 48 * 6.283) * r, z = T.z + Math.sin(k / 48 * 6.283) * r, y = __G.terrainH(x, z); if (y < -0.3 && y > -0.42 && fd.every(c => Math.hypot(c[0] - x, c[1] - z) > 40)) fd.push([Math.round(x), Math.round(z)]); }
    window.__FIX = { town: [T.x, T.z], ford: fd }; return __FIX; })()`, 'the town and the shallows candidates');
  await h.eval(`(() => { const T = __G.terrainH; for (const C of __FIX.ford) for (let k = 0; k < 48; k++) { const a = k / 48 * 6.283, ux = Math.sin(a), uz = Math.cos(a); let P = null, dP = 0; for (let d = 0; d < 70; d += 1.5) { const hh = T(C[0] + ux * d, C[1] + uz * d); if (hh < -0.44) break; if (hh <= -0.27) { P = [C[0] + ux * d, C[1] + uz * d]; dP = d; break; } } const S0 = [C[0] - ux * 14, C[1] - uz * 14]; if (!P || T(S0[0], S0[1]) < 0.3) continue; for (const s of [1, -1]) { const tx = -uz * s, tz = ux * s; let ok = true; for (let q = 0; q <= 16 && ok; q += 2) { const hh = T(P[0] + tx * q, P[1] + tz * q); if (hh < -0.45 || hh > 0.1) ok = false; } if (!ok) continue; const Q = [P[0] + tx * 16, P[1] + tz * 16]; let R = null; for (let d = 0; d < 60; d += 2) { const x = Q[0] - ux * d, z = Q[1] - uz * d, hh = T(x, z); if (hh < -0.45) { R = null; break; } if (hh > 0.4) { R = [x - ux * 8, z - uz * 8]; break; } } if (!R) continue; const pts = [], seg = (A, B, n) => { for (let i = 1; i <= n; i++) pts.push({ x: A[0] + (B[0] - A[0]) * i / n, z: A[1] + (B[1] - A[1]) * i / n }); }; const c = 6, P1 = [P[0] - ux * c, P[1] - uz * c], P2 = [P[0] + tx * c, P[1] + tz * c], Q1 = [Q[0] - tx * c, Q[1] - tz * c], Q2 = [Q[0] - ux * c, Q[1] - uz * c]; seg(S0, P1, Math.ceil((dP + 14 - c) / 4)); seg(P1, P2, 3); seg(P2, Q1, 2); seg(Q1, Q2, 3); seg(Q2, R, 8);   /* (ngc/bugsweep-2) the corners chamfered 6 m: at a right angle the follower asked for a turn tighter than the M151 can make (35.75 ft circle), ran 2.3 m wide over -0.52 m ground and waded 0.67 m: TOO DEEP (FORDING 0.53 m) */ window.__FP = pts; window.__FS = { S0, P, Q, R, u: [ux, uz] }; __WG.put(__M, S0[0] - ux * 4, S0[1] - uz * 4, Math.atan2(-ux, -uz)); return { from: C, S0: S0.map(Math.round), P: P.map(Math.round), Q: Q.map(Math.round), R: R.map(Math.round), depthP: +T(P[0], P[1]).toFixed(2), depthQ: +T(Q[0], Q[1]).toFixed(2), pts: pts.length }; } } return null; })()`, 'the ford (the finder of wheeledgame)');
  await h.expect('Array.isArray(window.__FP) && __FP.length > 8', 'a ford was found');
  // the ground along the whole path, every metre (the finder bounds the shallows leg at -0.45 m, not the way in)
  await h.eval(`(() => { const T = __G.terrainH, pts = [{ x: __FS.S0[0], z: __FS.S0[1] }, ...__FP], prof = []; let s = 0, minH = 1e9, at = null; for (let i = 1; i < pts.length; i++) { const a = pts[i - 1], b = pts[i], L = Math.hypot(b.x - a.x, b.z - a.z); for (let d = 0; d < L; d += 1) { const x = a.x + (b.x - a.x) * d / L, z = a.z + (b.z - a.z) * d / L, y = T(x, z); if (y < minH) { minH = y; at = [Math.round(x), Math.round(z), +s.toFixed(0)]; } if (Math.round(s) % 2 === 0) prof.push([+s.toFixed(0), +y.toFixed(2)]); s += 1; } } return { length: Math.round(s), deepest: +minH.toFixed(2), at, profile: prof }; })()`, 'the ground along the ford path (m along, terrain height; the sea at 0)');
  await h.wait(1500);
  await h.eval('__WG.st(__M)', 'at the start, before the follower');
  await h.eval(`(${P}.autopilot(__M, __FP, 5), __WG.track(__M), 1)`, 'driver.js follower at 5 m/s, samples every 0.25 s of game time');
  await h.waitFor('__WG.trk.some(t => t.depth > 0.15)', 120000); await h.wait(1500);
  await h.key('tap', 'KeyV'); await h.wait(300);
  await h.shot('in-the-ford-chase');
  await h.waitFor('__M.auto.done || __WG.gt() > 150', 200000);
  await h.eval('({ gameS: +__WG.gt().toFixed(1), done: __M.auto.done, n: __WG.trk.length, maxDepth: Math.max(...__WG.trk.map(t => t.depth)), wetS: +(__WG.trk.filter(t => t.depth > 0.05).length * 0.25).toFixed(1), end: __WG.st(__M), hud: __WG.hud(), events: __WG.ev.slice(0, 40) })', 'through the ford (game time)');
  await h.eval('__WG.trk.filter((t, i) => i % 4 === 0).map(t => [t.t, t.fi, t.x, t.z, t.kmh, t.gear, t.rpm, t.thr, t.brk, t.depth, t.ground, t.surf, t.slip])', 'every second: [t, follower i, x, z, km/h, gear, rpm, throttle, brake, depth, ground, surf, slip]');
  await h.shot('after-the-ford-chase');
  await h.expect('__M.auto.done && __WG.gt() <= 150', 'the follower finished the ford inside 150 s of game time');
  await h.expect('Math.max(...__WG.trk.map(t => t.depth)) > 0.15 && __M.sim.eng.running && !__M.sim.eng.hydrolock && __M.sim.depth < 0.05', 'forded (in and out again) and the engine ran on');
}
