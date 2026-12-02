// (ngc/bugsweep-2) PROBE for the deck M151 that "revs free and does not move" (integ-verify wheeledprobe part B):
// every footprint on the ALBATROSS's deck in ship coordinates (x starboard, z aft), the gap ahead of the jeep's nose,
// then W held with the sim's contact force, wheel loads / spin / tyre force, clutch torque and impact events logged.
//   CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/bugsweep-deck.mjs --no-benchmark
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 160000);
  await h.eval(`(window.__WG = {
    st: V => { const S = V.sim; return { id: V.id, kmh: +S.kmh.toFixed(1), gear: S.gear, rpm: Math.round(S.eng.rpm), run: S.eng.running, clutchTq: Math.round(S.clutchTq || 0), contactF: Math.round(S.contactForce || 0), hull: S.hullContact, wheels: S.wheels.map(W => [Math.round(W.N), +W.omega.toFixed(1), Math.round(W.ts.Fx), +(W.ts.slide || 0).toFixed(2)]), vel: S.vel.map(v => +v.toFixed(2)), surf: ['tarmac','wet','dirt','grass','sand','mud','deck','rock','snow'][S.wheels[0].surf], plat: V.P.plat ? V.P.plat.type : null, t: +__G.war.time.toFixed(1), ev: __WG.ev.splice(0) }; },
    ev: [],
    loc: V => { const c = __G.war.carrier, S = V.sim, s = __G.GR.toShip(c, S.pos[0], S.pos[1], S.pos[2]); return { x: +s.x.toFixed(2), y: +s.y.toFixed(2), z: +s.z.toFixed(2) }; },
    near: (V, local) => { const d = __G.crafts.toWorld(V, local); return __G.foot.spawnAt({ x: d.x, y: V.sim.pos[1] + 0.4, z: d.z, yaw: d.yaw - Math.PI / 2 }); },
    deck: () => { const c = __G.war.carrier, GR = __G.GR, out = []; for (const b of __G.crafts.bounds()) { const s = GR.toShip(c, b.x, 8, b.z); if (Math.abs(s.x) < 40 && Math.abs(s.z) < 80) out.push({ id: b.id || b.def && b.def.id || '?', lx: +s.x.toFixed(1), lz: +s.z.toFixed(1), yaw: +(b.yaw - c.yaw).toFixed(2), hl: +b.hl.toFixed(1), hw: +b.hw.toFixed(1), y0: +b.y0.toFixed(1), y1: +b.y1.toFixed(1) }); } return out; },
  }, 1)`);
  await h.eval('__G.GR.DECK_SPOTS', 'deck parks (ship frame)');
  await h.eval('__WG.deck()', 'every craft footprint on the deck (ship frame; id, centre, yaw rel. to the ship, half length / width)');
  await h.eval(`(() => { const V = __G.pool.list.find(V => V.type === 'm151' && V.home === 'deck'); window.__D = V; const c = __G.war.carrier, me = __WG.loc(V), L = V.sim.spec.dims.L;
    const ahead = __WG.deck().filter(b => Math.abs(b.lx - me.x) < 2.5 && b.lz < me.z && b.id !== V.id).sort((a, b) => b.lz - a.lz)[0];
    return { jeep: me, L, nose: +(me.z - L / 2).toFixed(2), ahead, gap: ahead ? +((me.z - L / 2) - (ahead.lz + ahead.hl)).toFixed(2) : null }; })()`, 'the deck M151, what stands ahead of its nose and the gap');
  // in, start, record the sim's events
  await h.key('tap', 'KeyY'); await h.wait(400);
  await h.eval('__WG.near(__D, [-1.6, 0, 0.05])'); await h.wait(600); await h.key('tap', 'KeyY'); await h.wait(400);
  await h.expect('__G.G.craft === __D.id', 'in the deck M151');
  await h.eval(`(() => { const S = __D.sim, s0 = S.step; S.step = (dt, c, env) => { const ev = s0(dt, c, env); for (const e of ev) if (e.e === 'impact' || e.e === 'scrape' || e.e === 'stall') { if (e.e === 'impact') __WG.impacts = (__WG.impacts || 0) + 1; __WG.ev.push({ e: e.e, id: e.id && typeof e.id === 'object' ? (e.id.id || e.id.label || 'craft') : e.id, speed: e.speed && +e.speed.toFixed(2), t: +__G.war.time.toFixed(1) }); } return ev; }; return 1; })()`);
  await h.key('tap', 'KeyI'); await h.waitFor('__D.sim.eng.running', 32000);
  await h.eval(`(() => { const c = __G.war.carrier; __G.war.orderCarrier(c.p.x - Math.sin(c.yaw + 0.6) * 700, c.p.z - Math.cos(c.yaw + 0.6) * 700); window.__d0 = __WG.loc(__D); return Object.assign(__WG.st(__D), { loc: __d0 }); })()`, 'running, before W');
  // the scenes' own deck leg (vehicle.mjs / wheeledgame.mjs step 5): W until 10 m along the deck (polled every frame), then the brakes
  await h.key('down', 'KeyW'); await h.wait(1500); await h.eval('Object.assign(__WG.st(__D), { loc: __WG.loc(__D), thr: __D.inp.throttle })', 'deck W held 1.5 s');
  await h.waitFor('__d0.z - __WG.loc(__D).z > 8', 30000); await h.eval('Object.assign(__WG.st(__D), { loc: __WG.loc(__D) })', 'at 8 m: W off, brakes on');
  await h.key('up', 'KeyW'); await h.key('down', 'KeyS'); await h.waitFor('Math.abs(__D.sim.speed) < 0.3', 30000); await h.key('up', 'KeyS'); await h.wait(500);
  await h.eval('Object.assign(__WG.st(__D), { loc: __WG.loc(__D), hud: document.getElementById("alt").textContent, msg: document.getElementById("msg").textContent })', 'after W released');
  await h.key('tap', 'KeyV'); await h.wait(800); await h.shot('deck-m151-after-w-chase');
  await h.eval('({ gone: +(__d0.z - __WG.loc(__D).z).toFixed(2), impacts: __WG.impacts || 0, gapToTruck: +((__WG.loc(__D).z - 1.7) - (__WG.deck().filter(b => b.id === "m35-12")[0].lz + 3.4)).toFixed(2) })', 'the stop (gap = the jeep nose to the truck tail, m)');
  await h.expect('__d0.z - __WG.loc(__D).z > 8 && (__D.sim.contactForce || 0) === 0 && !(__WG.impacts > 0)', 'the deck M151 drove 8 m along the deck and stopped clear of everything (no impact event at all)');
  await h.expect('__D.P.plat === __G.war.carrier && Math.abs(__WG.loc(__D).x - __d0.x) < 1.5', 'on the deck, straight along it');
}
