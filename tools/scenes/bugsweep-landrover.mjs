// (ngc/bugsweep-2) PROBE for wheeledgame step 4: the commandeered parked town Land Rover that would not move with W held
// (idle rpm, gear 1, 0 km/h, COOLANT LEAK in its HUD; integ-verify run 2026-11-03_08-54-35). Repeats the scene's own
// moves: the player's M151 teleported to the town's nearest road point + (3, 3) (twice: once so the kerbside cars spawn,
// once as step 4 does), what that lands on, then Y out, the nearest civilian car, Y in, I, W held 6 s with the driver's
// pedals (sim.lastCtl), the engine's throttle, the damage state and the sim's events logged every second.
//   CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/bugsweep-landrover.mjs --no-benchmark
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 160000);
  await h.eval(`(window.__WG = {
    P: () => __G.pool,
    st: V => { const S = V.sim, c = S.lastCtl || {}, d = V.dmg.state; return { id: V.id, x: +S.pos[0].toFixed(1), y: +S.pos[1].toFixed(2), z: +S.pos[2].toFixed(1), kmh: +S.kmh.toFixed(1), gear: S.gear, rpm: Math.round(S.eng.rpm), run: S.eng.running, engThr: +(S.eng.thr || 0).toFixed(2), power: +(S.mods.power ?? 1).toFixed(2), ctl: { thr: +(c.throttle || 0).toFixed(2), brk: +(c.brake || 0).toFixed(2), clutch: +(c.clutch || 0).toFixed(2), gear: c.gear, hb: c.handbrake }, inp: { thr: +V.inp.throttle.toFixed(2), brk: +V.inp.brake.toFixed(2), hb: V.inp.handbrake }, clutchTq: Math.round(S.clutchTq || 0), contactF: Math.round(S.contactForce || 0), onG: S.onGround, wheels: S.wheels.map(W => [Math.round(W.N), +W.omega.toFixed(1)]), pitch: +S.pitch.toFixed(3), roll: +S.roll.toFixed(3), dmg: { engine: +d.engine.toFixed(2), coolLeak: +d.coolLeak.toFixed(3), coolant: +d.coolant.toFixed(2), oilLeak: +d.oilLeak.toFixed(3), fuelLeak: +d.fuelLeak.toFixed(3), gearbox: +d.gearbox.toFixed(2), seized: S.eng.seized, tyres: d.tyres.map(t => +t.pressure.toFixed(2)) }, plat: V.P.plat ? V.P.plat.type : null, asleep: V.asleep, owner: V.owner, t: +__G.war.time.toFixed(1), ev: __WG.ev.splice(0) }; },
    ev: [],
    hook: V => { const S = V.sim, s0 = S.step; if (S._hooked) return; S._hooked = true; S.step = (dt, c, env) => { const ev = s0(dt, c, env); for (const e of ev) __WG.ev.push({ v: V.id, e: e.e, id: e.id && (e.id.id || e.id), speed: e.speed && +e.speed.toFixed(2), t: +__G.war.time.toFixed(1) }); return ev; }; },
    near: (V, local) => { const d = __G.crafts.toWorld(V, local); return __G.foot.spawnAt({ x: d.x, y: V.sim.pos[1] + 0.4, z: d.z, yaw: d.yaw - Math.PI / 2 }); },
    face: (x, z) => { const W = __G.foot.W; return __G.marine.aim(Math.atan2(-(x - W.x), -(z - W.z)), -0.1); },
    put: (V, x, z, yaw) => V.spawnAt({ x, z, yaw }, { running: true }),
    around: (x, z, r) => __G.pool.list.filter(V => V.exists && Math.hypot(V.sim.pos[0] - x, V.sim.pos[2] - z) < r).map(V => ({ id: V.id, d: +Math.hypot(V.sim.pos[0] - x, V.sim.pos[2] - z).toFixed(1), x: +V.sim.pos[0].toFixed(1), z: +V.sim.pos[2].toFixed(1), y: +V.sim.pos[1].toFixed(2), yaw: +(-V.sim.heading).toFixed(2), pitch: +V.sim.pitch.toFixed(3), roll: +V.sim.roll.toFixed(3), asleep: V.asleep, owner: V.owner })),
    hud: () => ({ line: document.getElementById('alt').textContent, hint: document.getElementById('hint').textContent, msg: document.getElementById('msg').textContent }),
  }, 1)`);
  const P = '__WG.P()';
  await h.eval(`(() => { const V = ${P}.list.find(V => V.type === 'm151' && V.home && V.home.name === 'HOME ISLAND'); window.__M = V; __WG.hook(V); return V.id; })()`, 'the player jeep');
  await h.eval(`(() => { const S = __WORLD.net.settlementsNear(6200, 1300, 3200).filter(s => s.size !== 'hamlet' && Math.max(Math.abs(s.x), Math.abs(s.z)) > 4900).sort((a, b) => Math.hypot(a.x - 6200, a.z - 1300) - Math.hypot(b.x - 6200, b.z - 1300)), T = S[0];
    for (let r = 0; r < 3200; r += 400) for (let k = 0; k < 8; k++) __WORLD.roadAt(T.x + Math.cos(k / 8 * 6.283) * r, T.z + Math.sin(k / 8 * 6.283) * r);
    window.__FIX = { town: [T.x, T.z] }; const q = __WORLD.net.nearestRoad(T.x, T.z, 80); window.__q = { x: q.x, z: q.z, s: q.s, hw: q.R.hw, type: q.R.type }; return { town: __FIX.town, q: __q }; })()`, 'the town and its nearest road point');
  // 1st teleport (as step 2 did: the kerbside cars spawn round the player), then wait for them
  await h.key('tap', 'KeyY'); await h.wait(300); await h.eval('(__G.G.craft === "foot" ? (__WG.near(__M, __M.seats[0].door), 1) : 0)'); await h.wait(300); await h.key('tap', 'KeyY'); await h.wait(300);
  await h.expect('__G.G.craft === __M.id', 'in the jeep');
  await h.eval('(__WG.put(__M, __q.x + 3, __q.z + 3, 0), 1)'); await h.wait(2500);
  await h.waitFor(`${P}.list.some(V => V.owner === 'civ')`, 80000); await h.wait(1500);
  await h.eval('__WG.around(__q.x + 3, __q.z + 3, 12)', 'vehicles within 12 m of the step-4 spot (before the second teleport)');
  await h.eval(`(() => { for (const V of ${P}.list) if (V.owner === 'civ') __WG.hook(V); return ${P}.list.filter(V => V.owner === 'civ').length; })()`, 'parked cars hooked');
  // the step-4 teleport itself: onto whatever stands at q + (3, 3)
  await h.eval('(__WG.ev.length = 0, __WG.put(__M, __q.x + 3, __q.z + 3, 0), 1)'); await h.wait(2500);
  await h.eval('({ jeep: __WG.st(__M), around: __WG.around(__q.x + 3, __q.z + 3, 12) })', 'after the step-4 teleport: the jeep, the cars round it, the events');
  await h.key('tap', 'KeyV'); await h.wait(600); await h.shot('after-the-teleport-chase');
  await h.key('tap', 'KeyY'); await h.wait(400);
  await h.expect("__G.G.craft === 'foot'", 'out of the jeep');
  await h.eval(`(() => { const S = __M.sim; let best = null, bd = 1e9; for (const V of ${P}.list) if (V.owner === 'civ') { const d = Math.hypot(V.sim.pos[0] - S.pos[0], V.sim.pos[2] - S.pos[2]); if (d < bd) { bd = d; best = V; } } window.__C = best; __WG.near(best, best.seats[0].door.map((v, i) => i === 0 ? v * 1.6 : v)); return Object.assign(__WG.st(best), { d: +bd.toFixed(1), label: best.label }); })()`, 'the nearest parked car, before the commandeer');
  await h.wait(800); await h.eval("(__G.foot.view = 'third', __WG.face(__C.sim.pos[0], __C.sim.pos[2]), 1)"); await h.wait(600); await h.shot('by-the-parked-car');
  await h.key('tap', 'KeyY'); await h.wait(400);
  await h.expect("__G.G.craft === __C.id && __C.owner === 'player'", 'commandeered');
  await h.eval('__WG.st(__C)', 'in the car');
  await h.key('tap', 'KeyI'); await h.waitFor('__C.sim.eng.running', 32000); await h.wait(500);
  await h.eval('Object.assign(__WG.st(__C), { hud: __WG.hud() })', 'running, before W');
  await h.key('down', 'KeyW');
  for (let k = 1; k <= 6; k++) { await h.wait(1000); await h.eval('(window.__vmax = Math.max(window.__vmax || 0, __C.sim.kmh), Object.assign(__WG.st(__C), { hud: __WG.hud().line, vmax: +__vmax.toFixed(1) }))', `W held ${k} s`); }
  await h.key('up', 'KeyW'); await h.key('tap', 'KeyV'); await h.wait(600); await h.shot('car-after-w-chase');
  await h.eval('__WG.around(__C.sim.pos[0], __C.sim.pos[2], 10)', 'vehicles round the car');
  await h.expect('window.__vmax > 8', 'the commandeered car drove (its best speed while W was held; it meets the car parked ~15 m ahead on the row after ~4 s)');
}
