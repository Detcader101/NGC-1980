// (ngc/integ-verify) PROBE for wheeledgame's two drive fails: (A) a commandeered Land Rover 109 that would not move
// with W held (idle RPM, 0 km/h), (B) the deck M151's 12 m drive along the deck under way (a 100 s wall-clock wait).
// Logs the inputs the sim sees every second of game time.   CHROME_PATH=... node snap.mjs scenes/wheeledprobe.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 160000);
  await h.eval(`(window.__WG = {
    P: () => __G.pool,
    st: V => { const S = V.sim; return { id: V.id, seat: V.seats[V.seat].label, x: +S.pos[0].toFixed(1), y: +S.pos[1].toFixed(2), z: +S.pos[2].toFixed(1), kmh: +S.kmh.toFixed(1), gear: S.gear, rpm: Math.round(S.eng.rpm), run: S.eng.running, surf: ['tarmac','wet','dirt','grass','sand','mud','deck','rock','snow'][S.wheels[0].surf], depth: +S.depth.toFixed(2), bridge: V.onBridge !== null, plat: V.P.plat ? V.P.plat.type : null, pitch: +S.pitch.toFixed(3), roll: +S.roll.toFixed(3), up: +S.up[1].toFixed(3), fuel: +S.fuelL.toFixed(1), wreck: V.wrecked }; },
    hud: () => ({ line: document.getElementById('alt').textContent, hint: document.getElementById('hint').textContent, weap: document.getElementById('weap').textContent }),
    near: (V, local) => { const d = __G.crafts.toWorld(V, local); return __G.foot.spawnAt({ x: d.x, y: V.sim.pos[1] + 0.4, z: d.z, yaw: d.yaw - Math.PI / 2 }); },
    face: (x, z) => { const W = __G.foot.W; return __G.marine.aim(Math.atan2(-(x - W.x), -(z - W.z)), -0.1); },
    put: (V, x, z, yaw) => V.spawnAt({ x, z, yaw }, { running: true }),
    road: (x, z) => __WORLD.roadAt(x, z),
    trk: [], track: V => { __WG.trk = []; clearInterval(__WG.tI); __WG.tI = setInterval(() => __WG.trk.push(__WG.st(V)), 400); },
    loc: V => { const c = __G.war.carrier, S = V.sim, s = __G.GR.toShip(c, S.pos[0], S.pos[1], S.pos[2]); return { x: +s.x.toFixed(3), y: +s.y.toFixed(3), z: +s.z.toFixed(3) }; },
  }, 1)`);
  await h.eval(`(window.__Q = V => { const S = V.sim; return Object.assign(__WG.st(V), { inp: V.inp, ctl: S.ctl, thr: S.throttle, clutch: S.clutch, hb: S.handbrake ?? S.park, brake: S.brake, owner: V.owner, t: +__G.war.time.toFixed(1) }); }, 1)`);
  // ---- A: a Land Rover 109 spawned at the home motor pool, commandeered and driven
  await h.key('tap', 'KeyY'); await h.wait(400);
  await h.eval(`(() => { const V = __G.pool.spawnLandRover(__G.HOME_B.isl, { colour: 0x6a7f3a, owner: 'civ' }); window.__C = V; __WG.near(V, V.seats[0].door.map((v, i) => i === 0 ? v * 1.6 : v)); return __WG.st(V); })()`, 'Land Rover spawned');
  await h.wait(600); await h.eval('__WG.hud().hint', 'hint'); await h.key('tap', 'KeyY'); await h.wait(400);
  await h.expect("__G.G.craft === __C.id", 'in the Land Rover');
  await h.key('tap', 'KeyI'); await h.waitFor('__C.sim.eng.running', 32000); await h.wait(500); await h.eval('__Q(__C)', 'running, before W');
  await h.key('down', 'KeyW');
  for (let k = 1; k <= 6; k++) { await h.wait(1000); await h.eval('__Q(__C)', `W held ${k} s`); }
  await h.key('up', 'KeyW'); await h.key('tap', 'KeyV'); await h.wait(600); await h.shot('landrover-after-w');
  await h.expect('__C.sim.kmh > 8 || Math.abs(__C.sim.speed) > 2', 'the commandeered Land Rover drives');
  await h.key('down', 'KeyS'); await h.waitFor('Math.abs(__C.sim.speed) < 0.4', 60000); await h.key('up', 'KeyS');
  // ---- B: the deck M151 along the deck while she sails and turns
  await h.key('tap', 'KeyY'); await h.wait(400);
  await h.eval(`(() => { const V = __WG.P().list.find(V => V.type === 'm151' && V.home === 'deck'); window.__D = V; return __WG.near(V, [-1.6, 0, 0.05]); })()`, 'by the deck M151');
  await h.wait(600); await h.key('tap', 'KeyY'); await h.wait(400);
  await h.expect('__G.G.craft === __D.id', 'in the deck M151');
  await h.key('tap', 'KeyI'); await h.waitFor('__D.sim.eng.running', 32000);
  await h.eval(`(() => { const c = __G.war.carrier; __G.war.orderCarrier(c.p.x - Math.sin(c.yaw + 0.6) * 700, c.p.z - Math.cos(c.yaw + 0.6) * 700); window.__d0 = __WG.loc(__D); return __d0; })()`, 'deck spot');
  await h.key('down', 'KeyW');
  for (let k = 1; k <= 8; k++) { await h.wait(2000); await h.eval('Object.assign(__Q(__D), { loc: __WG.loc(__D) })', `deck W held ${k * 2} s`); }
  await h.key('up', 'KeyW'); await h.key('tap', 'KeyV'); await h.wait(600); await h.shot('deck-m151-after-w');
  await h.expect('__d0.z - __WG.loc(__D).z > 12', 'the deck M151 drove 12 m along the deck in 16 s of game time');
  await h.expect('__D.P.plat === __G.war.carrier && Math.abs(__WG.loc(__D).x - __d0.x) < 1.5', 'on the deck, straight along it');
}
