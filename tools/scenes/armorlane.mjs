// (ngc/armor-mission) PROBE: the AI tank driver on the home island's lane with the parked vehicles in place (the
// motor pool's jeep and truck, the village's kerbside cars) - three drives from the motor pool spot to the end of the
// zone lane (armorgame step 1), every one must arrive; then a deliberate jam: the M60 nose-on 2.5 m from a parked car,
// ordered past it, must get round. Logs the stuck episodes (D.jam, tries, off) and whether any parked vehicle stands on
// the lane (world.roadAt at its position).   CHROME_PATH=... node snap.mjs scenes/armorlane.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 120000); await h.wait(500);
  await h.eval(`(() => { const s = __G.GR.motorPool(__G.HOME_B.isl, 4.6); window.__mp = s; const G = window.__WORLD.roadGraph(__G.HOME_B.isl.x, __G.HOME_B.isl.z, 200), R = G.roads.find(r => r.kind === 'zone') || G.roads[0]; const pts = []; for (let i = 4; i < R.xs.length; i += 2) pts.push([R.xs[i], R.zs[i]]); window.__road = pts;
    window.__E = __G.AW.env(null); window.__P = () => { const D = __G.m60C, o = D.fm.origin(), d = D.driver; __E.prep(o[0], o[2]); const obs = __E.obstacles(o[0], o[2], 6).map(b => ({ id: b.id, d: +Math.hypot(b.x - o[0], b.z - o[2]).toFixed(1) })).filter(b => b.d < 9 && b.id !== 'craft:m60'); return { t: +__G.war.time.toFixed(1), x: Math.round(o[0]), z: Math.round(o[2]), kmh: +(D.fm.out.fwd * 3.6).toFixed(1), st: d.state, i: d.i, tries: d.tries, jams: d.jams, off: d.off, jam: d.jam && d.jam.id, back: +d.backT.toFixed(1), avoid: d.avoiding, dist: Math.round(d.dist), obs }; };
    // the parking fault check: every parked vehicle near the home pad against the road net
    const RA = window.__WORLD.roadAt, park = __G.pool.list.filter(V => V.exists && Math.hypot(V.sim.pos[0] - __G.HOME_B.isl.pad.x, V.sim.pos[2] - __G.HOME_B.isl.pad.z) < 120).map(V => { const r = RA(V.sim.pos[0], V.sim.pos[2]); return { id: V.id, x: Math.round(V.sim.pos[0]), z: Math.round(V.sim.pos[2]), onRoad: !!r, dist: r ? +r.dist.toFixed(1) : null, hw: r ? r.hw : null }; });
    window.__park = park; const mpr = RA(s.x, s.z);
    return { spot: [Math.round(s.x), Math.round(s.z)], spotOnRoad: !!mpr, pad: [Math.round(__G.HOME_B.isl.pad.x), Math.round(__G.HOME_B.isl.pad.z), __G.HOME_B.isl.pad.r], roadStart: [Math.round(R.xs[0]), Math.round(R.zs[0])], roadHw: R.hw, pts: pts.map(p => p.map(Math.round)), park }; })()`, 'the lane, the motor pool spot and the parked vehicles');
  await h.expect('!window.__park.some(p => p.onRoad) && !!window.__mp', 'no parked vehicle near the home pad stands on a road');
  for (let run = 1; run <= 3; run++) {
    await h.eval(`(() => { __G.m60C.spawnAt(Object.assign({}, window.__mp, { state: 'hot' })); __G.m60C.order(window.__road, { speed: 5, arrive: 4 }); __G.crafts.control('m60', 0, 'foot'); __G.m60C.view = 'chase'; __G.m60C.orbit.yaw = 2.4; __G.m60C.orbit.pitch = 0.5; window.__jams = []; return 1; })()`, 'lane run ' + run);
    for (let k = 0; k < 50; k++) {
      await h.wait(4000); const r = await h.eval('__P()', `run ${run} +${(k + 1) * 4} s`);
      if (r && r.st !== 'driving') break;
      if (run === 1 && k === 3) await h.shot('run1-lane-past-the-motor-pool');
    }
    await h.shot(`run${run}-lane-end`);
    await h.expect("__G.m60C.driver.state === 'arrived' && __G.m60C.driver.dist < 6", `lane run ${run}: the M60 arrived at the end of the lane`);
  }
  // the jam: nose-on to a parked kerbside car (the nearest civilian car to the lane's mid point), ordered past it
  await h.eval(`(() => { const pts = window.__road, m = pts[Math.floor(pts.length / 2)]; let car = null, bd = 1e9; for (const V of __G.pool.list) { if (!V.exists || V.owner !== 'civ') continue; const d = Math.hypot(V.sim.pos[0] - m[0], V.sim.pos[2] - m[1]); if (d < bd) { bd = d; car = V; } } if (!car) return null; const cx = car.sim.pos[0], cz = car.sim.pos[2]; const RA = window.__WORLD.roadAt(cx, cz); const hd = Math.atan2(-(m[0] - cx), -(m[1] - cz)); const ax = cx - Math.sin(hd) * -1, az = cz - Math.cos(hd) * -1; /* the tank 6.5 m short of the car, facing it */ const yaw = Math.atan2(-(cx - ax), -(cz - az)); const sx = cx + Math.sin(yaw) * 6.5, sz = cz + Math.cos(yaw) * 6.5; __G.m60C.spawnAt({ x: sx, z: sz, yaw, state: 'hot' }); const past = [cx - Math.sin(yaw) * 20, cz - Math.cos(yaw) * 20]; window.__past = past; __G.m60C.order([past], { speed: 4, arrive: 3 }); __G.crafts.control('m60', 0, 'foot'); __G.m60C.view = 'chase'; __G.m60C.orbit.yaw = 2.6; __G.m60C.orbit.pitch = 0.5; return { car: car.id, at: [Math.round(cx), Math.round(cz)], carOnRoad: !!RA, tank: [Math.round(sx), Math.round(sz)], past: past.map(Math.round) }; })()`, 'the jam: nose-on to a parked car');
  await h.wait(1500); await h.shot('jam-nose-on-to-the-car');
  for (let k = 0; k < 30; k++) { await h.wait(4000); const r = await h.eval('__P()', `jam +${(k + 1) * 4} s`); if (r && r.st !== 'driving') break; if (k === 2) await h.shot('jam-backing-off'); }
  await h.shot('jam-end');
  await h.expect("__G.m60C.driver.state === 'arrived' && Math.hypot(__G.m60C.fm.origin()[0] - __past[0], __G.m60C.fm.origin()[2] - __past[1]) < 6", 'the M60 got round the parked car to the point 20 m past it');
  await h.expect("__G.pool.list.every(V => !V.exists || V.owner !== 'civ' || !V.wrecked)", 'no parked car was wrecked');
}
