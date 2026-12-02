// (ngc/integ-verify) PROBE: the M113 spawned on ALBATROSS DECK PARK 2 (armorgame.mjs step 4) - is it attached to the
// ship (carried) or does the ship sail from under it? Logs the ship frame, the deck under it, the loads, over a few
// seconds of game time.   CHROME_PATH=... node snap.mjs scenes/m113deckprobe.mjs
// (ngc/armor-mission) part A now uses the ORIGINAL call, GR.deckSpot(1): the game's deckSpot skips occupied parks, so
// it must be a free one (not the fleet's M35 on PARK 2), the M113 must not be inside any other craft, and it must stay
// put on control and through the carrier's turn.
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 120000); await h.wait(500);
  await h.eval(`(window.__R = () => { const c = __G.war.carrier, D = __G.m113C, o = D.fm.origin(), l = __G.GR.toShip(c, o[0], o[1], o[2]), f = D.fm;
    return { t: +__G.war.time.toFixed(2), ship: [l.x, l.y, l.z].map(v => +v.toFixed(2)), y: +o[1].toFixed(2), deckY: +__G.war.deckY(o[0], o[2]).toFixed(2), shipAt: __G.war.shipAt(o[0], o[2]) === c,
      load: f.load.map(v => Math.round(v)), vel: f.vel.map(v => +v.toFixed(2)), shipV: [+c.v.x.toFixed(2), +c.v.z.toFixed(2)], shipP: [Math.round(c.p.x), +c.p.y.toFixed(2), Math.round(c.p.z)], heave: c.att ? +c.att.heave.toFixed(2) : null, soil: f.soil.join('/'), afloat: f.water.afloat, hud: String(D.hud ? D.hud() : "").match(/ALBATROSS DECK|DECK|PAVED|SAND|GRASS|DIRT/)?.[0] || null, drv: D.driver.state }; }, 1)`);
  await h.eval(`(() => { const c = __G.war.carrier, s = __G.GR.deckSpot(1), k0 = 1; window.__spot = s; const L = __G.GR.toShip(c, s.x, s.y, s.z), lz = Math.round(L.z), lx = Math.round(L.x * 10) / 10; window.__slx = lx; window.__slz = lz; s.k = k0; return { spot: s.name, k: s.k, free: __G.GR.clearAt(s.x, s.z, 3.2), parks: __G.GR.deckSpots().map(q => q.name), fleet: __G.pool.list.filter(V => V.exists && V.home === 'deck').map(V => ({ id: V.id, d: +Math.hypot(V.sim.pos[0] - s.x, V.sim.pos[2] - s.z).toFixed(1) })), sx: Math.round(s.x), sz: Math.round(s.z), sy: +s.y.toFixed(2), plat: s.plat === c, localDeck: c.parts.localDeck ? +c.parts.localDeck(lx, lz).toFixed(2) : null, deckYspot: +__G.war.deckY(s.x, s.z).toFixed(2), shipAtSpot: __G.war.shipAt(s.x, s.z) === c, shipLocal: (() => { const l = __G.GR.toShip(c, s.x, s.y, s.z); return [l.x, l.y, l.z].map(v => +v.toFixed(2)); })(), cp: [Math.round(c.p.x), +c.p.y.toFixed(2), Math.round(c.p.z)], cyaw: +c.yaw.toFixed(3), cv: [+c.v.x.toFixed(2), +c.v.z.toFixed(2)], dims: c.dims, halfW: c.parts.halfW }; })()`, 'spot 1');
  await h.eval(`(__G.toHeli("BACK TO THE DECK"), 1)`); await h.wait(500);
  await h.expect(`__G.GR.clearAt(__spot.x, __spot.z, 3.2, __G.m113C) && __G.pool.list.every(V => !V.exists || Math.hypot(V.sim.pos[0] - __spot.x, V.sim.pos[2] - __spot.z) > 5)`, 'the ORIGINAL GR.deckSpot(1) is a free park: nothing of the fleet within 5 m, GR.clearAt true');
  await h.eval(`(() => { __G.m113C.spawnAt(window.__spot); return __R(); })()`, 'right after spawnAt');
  await h.wait(200); await h.eval('__R()', '+0.2 s');
  await h.wait(500); await h.eval('__R()', '+0.7 s');
  await h.eval(`(__G.crafts.control('m113', 1, 'foot'), __G.m113C.view = 'chase', 1)`); await h.wait(300); await h.eval('__R()', 'after control (+1.0 s)');
  await h.expect(`(() => { const r = __R(); return Math.max(...r.load) < 3e5 && Math.hypot(r.vel[0], r.vel[2]) < 0.3; })()`, 'on control the track loads are its weight (no obstacle push) and it does not move');
  await h.wait(2000); await h.eval('__R()', '+3 s'); await h.shot('m113-deck-3s');
  await h.wait(3000); await h.eval('__R()', '+6 s'); await h.shot('m113-deck-6s');
  await h.expect(`(() => { const r = __R(); return Math.hypot(r.ship[0] - __slx, r.ship[2] - __slz) < 1.5 && !r.afloat; })()`, 'the M113 is still on its deck park in the ship frame after 6 s');
  // the ship under way and turning, as armorgame step 4 orders it
  await h.eval(`(() => { const c = __G.war.carrier; __G.war.orderCarrier(c.p.x - Math.sin(c.yaw + 0.6) * 700, c.p.z - Math.cos(c.yaw + 0.6) * 700); window.__t0 = __G.war.time; return 1; })()`);
  await h.waitFor('__G.war.time - __t0 >= 12', 600000); await h.eval('__R()', 'after 12 s of the turn'); await h.shot('m113-deck-after-the-turn');
  await h.expect(`(() => { const r = __R(); return Math.hypot(r.ship[0] - __slx, r.ship[2] - __slz) < 0.5 && !r.afloat; })()`, 'the M113 stayed on its spot in the ship frame through the turn');
  // ---- part B: the AI driver on the lane from the motor pool (armorgame step 1): where does it get stuck, against what?
  await h.eval(`(() => { const s = __G.GR.motorPool(__G.HOME_B.isl, 4.6); window.__mp = s; __G.m60C.spawnAt(Object.assign({}, s, { state: 'hot' })); const G = window.__WORLD.roadGraph(__G.HOME_B.isl.x, __G.HOME_B.isl.z, 200), R = G.roads.find(r => r.kind === 'zone') || G.roads[0]; const pts = []; for (let i = 4; i < R.xs.length; i += 2) pts.push([R.xs[i], R.zs[i]]); window.__road = pts; __G.m60C.order(pts, { speed: 5, arrive: 4 }); __G.crafts.control('m60', 0, 'foot'); __G.m60C.view = 'chase';
    window.__E = __G.AW.env(null); window.__P = () => { const D = __G.m60C, o = D.fm.origin(), d = D.driver; __E.prep(o[0], o[2]); const obs = __E.obstacles(o[0], o[2], 5).map(b => ({ id: b.id, kind: b.kind, d: +Math.hypot(b.x - o[0], b.z - o[2]).toFixed(1), r: b.r, top: b.top })).filter(b => b.d < 8); return { t: +__G.war.time.toFixed(1), x: Math.round(o[0]), z: Math.round(o[2]), kmh: +(D.fm.out.fwd * 3.6).toFixed(1), st: d.state, i: d.i, tries: d.tries, stuckT: +d.stuckT.toFixed(1), dist: Math.round(d.dist), soil: D.fm.soil.join('/'), obs }; }; return { spot: [Math.round(s.x), Math.round(s.z)], pts: pts.map(p => p.map(Math.round)) }; })()`, 'road route');
  for (let k = 0; k < 40; k++) { await h.wait(4000); await h.eval('__P()', `lane +${(k + 1) * 4} s`); const st = await h.eval("__G.m60C.driver.state"); if (st !== 'driving') break; }
  await h.shot('m60-lane-end');
  await h.eval('(__G.m60C.orbit.yaw = 2.4, __G.m60C.orbit.pitch = 0.5, 1)'); await h.wait(500); await h.shot('m60-lane-end-from-above');
  await h.expect("__G.m60C.driver.state !== 'stuck'", 'the M60 AI driver did not get stuck on the lane');
}
