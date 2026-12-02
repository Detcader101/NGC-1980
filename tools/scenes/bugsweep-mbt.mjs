// (ngc/bugsweep-2) PROBE: the seized MBTs' static trim in the real game. Spawns an M1A2 and a T-90M (the ground sim's
// trackfm drive, full detail) on the two flattest patches of SANDBAR, lets them settle, reads the hull pitch against the
// ground's own grade under each (as mbttrack's slope test measures it: 3 m ahead and astern) and takes side and
// front-quarter pictures. Before the preload fix the M1A2 sat 1.96 deg and the T-90M 1.71 deg nose-up on flat ground.
//   CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/bugsweep-mbt.mjs --no-benchmark
const HOOK = `(() => { const G = __G, T = G.THREE, r = G.renderer, cam = new T.PerspectiveCamera(50, 1, 0.3, 2500), orig = r.render.bind(r);
  const t = new T.Vector3(), p = new T.Vector3();
  r.render = (s, c) => {
    const m = window.__cam; if (c !== G.zCam || !m || (!m.follow && !m.at)) return orig(s, c);
    if (m.follow) { const u = m.follow; t.set(u.x ?? u.p.x, (u.y ?? u.p.y) + (m.ty ?? 1.2), u.z ?? u.p.z); p.set(t.x + Math.sin(m.yaw) * m.d, t.y + m.h, t.z + Math.cos(m.yaw) * m.d); }
    else { p.set(...m.at); t.set(...m.look); }
    { const gy = Math.max(G.terrainH(p.x, p.z), 0); if (p.y < gy + 1.2) p.y = gy + 1.2; }
    cam.position.copy(p); cam.up.set(0, 1, 0); cam.lookAt(t); cam.aspect = c.aspect; cam.updateProjectionMatrix();
    G.zCam.position.copy(p);
    return orig(s, cam);
  };
  window.__ff = (secs, dt = 1 / 30) => { const W = G.war; for (let i = 0; i < secs / dt; i++) { W.update(dt, G.PL, true); G.fx.update(dt); } return W.time; };
  // (ngc/bugsweep-2) the first camera yaw of a list whose line to the unit no visible mesh crosses short of the hull: the
  // 2026-11-10 run's M1A2 side picture was a fuel-farm wall and a post between the camera and the tank (not in I.structs)
  const rc = new T.Raycaster(), o = new T.Vector3(), q = new T.Vector3(), dir = new T.Vector3();
  window.__clearYaw = (u, yaws, d, h, ty) => { const tried = [];
    // the visible plain meshes of the world scene (the debug bridge has no scene: the carrier's root is it); no sprites,
    // instanced grass or skinned figures
    let root = G.war.carrier.mesh; while (root.parent) root = root.parent; const M = [];
    root.traverseVisible(x => { if (x.isMesh && !x.isInstancedMesh && !x.isSkinnedMesh) M.push(x); });
    rc.camera = G.zCam;
    for (const yaw of yaws) { q.set(u.x, u.y + ty, u.z); o.set(q.x + Math.sin(yaw) * d, q.y + h, q.z + Math.cos(yaw) * d);
      { const gy = Math.max(G.terrainH(o.x, o.z), 0); if (o.y < gy + 1.2) o.y = gy + 1.2; }
      const L = dir.subVectors(q, o).length(); dir.multiplyScalar(1 / L); rc.set(o, dir); rc.far = L - 6;
      const hit = rc.intersectObjects(M, false)[0];
      tried.push({ yaw: +yaw.toFixed(2), block: hit ? (hit.object.name || hit.object.type) + ' @' + hit.distance.toFixed(1) : null });
      if (!hit) return { yaw, clear: true, tried }; }
    return { yaw: yaws[0], clear: false, tried }; };
  return true; })()`;
export default async function (h) {
  await h.goto('?debug&kb&res=0.45');
  await h.waitFor('window.__G', 10000); await h.wait(500);
  await h.key('tap', 'Enter'); await h.waitFor(`__G.G.state === 'play'`, 10000); await h.wait(1200);
  await h.eval(HOOK);
  await h.eval(`(() => { const G = __G, I = G.ISLANDS.find(i => i.name === 'SANDBAR'), W = G.war, GS = W.ground.sim; GS.battle(I); GS.maps.bakeAll(); const T = GS.hAt; window.__I = I;   /* (ngc/bugsweep-2) the ground the drive stands on: the battle map's 2 m grid (GS.hAt), not terrainH - the 16:59 run's T-90M rolled 1.38 deg on a patch flat by terrainH */
    W.E.mat = 0; W.transT = 1e9; G.G.bench = true; W.ground.godPlayer = true;
    const hx = I.pad.x - 22, hz = I.pad.z + 14; G.H.reset(new G.THREE.Vector3(hx, T(hx, hz) + 1.9, hz), 0.6, true, 1); G.HI.setCollective(0);
    // the flattest 9 x 4.5 m patches (facing -z) on the island within 60 m of the pad, dry, clear of the Huey
    const C = []; for (let x = I.pad.x - 60; x <= I.pad.x + 60; x += 2) for (let z = I.pad.z - 60; z <= I.pad.z + 60; z += 2) {
      if (Math.hypot(x - hx, z - hz) < 14) continue;
      // (ngc/bugsweep-2) clear of the island's buildings, the hull by 10 m and both camera spots (17 m off the right flank, 16 m
      // off the front quarter) by 4 m: the 16:51 run put the M1A2 in SANDBAR's fuel farm and its side picture was a wall
      if (I.structs.some(s => !s.dead && (Math.hypot(s.x - x, s.z - z) < (s.r || 2) + 10 || Math.hypot(s.x - x - 17, s.z - z) < (s.r || 2) + 4 || Math.hypot(s.x - x - 11.4, s.z - z + 11.2) < (s.r || 2) + 4))) continue;
      let lo = 1e9, hi = -1e9;
      for (let dz = -5; dz <= 5; dz += 1) for (let dx = -3; dx <= 3; dx += 1) { const y = T(x + dx, z + dz); lo = Math.min(lo, y); hi = Math.max(hi, y); }
      if (lo < 0.5) continue; C.push({ x, z, relief: hi - lo, grade: (T(x, z - 3) - T(x, z + 3)) / 6 }); }
    C.sort((a, b) => a.relief - b.relief); const A = C[0], B = C.find(c => Math.hypot(c.x - A.x, c.z - A.z) >= 16);
    window.__spots = { m1a2: A, t90m: B }; return { pad: [I.pad.x, I.pad.z, I.pad.h], candidates: C.length, m1a2: A, t90m: B }; })()`, 'the two flattest patches on SANDBAR (relief = height range over the hull footprint, grade = ground rise ahead over 6 m)');
  await h.expect('__spots.m1a2 && __spots.t90m && __spots.m1a2.relief < 0.25 && __spots.t90m.relief < 0.25', 'two patches flat enough to read a trim (relief under 25 cm over the footprint)');
  // (in SANDBAR's battle, each in a squad of its own, frozen where it stands: the ground sim steps only battle units with a
  // squad AI - a unit added with no battle is never stepped, and its drive would show the placement, not the trim - and a
  // squad that sees the parked Huey drives off to an overwatch stand-off; a frozen squad asks for no movement, so the
  // drive brakes and the hull settles on its bars)
  await h.eval(`(() => { const GS = __G.war.ground.sim, B = GS.battle(__I); window.__u = {}; for (const id of ['m1a2', 't90m']) { const s = __spots[id]; const u = __u[id] = GS.addMBT(id, B, s.x, s.z, 0, { tag: '' }); GS.squadRW(B, [u], { type: 'hold' }).freeze = 1e9; } return Object.keys(__u).map(k => ({ id: k, x: __u[k].x, y: __u[k].y, z: __u[k].z })); })()`, 'both seized MBTs spawned facing north (-z) on the ground sim trackfm drive, holding');
  const read = id => `(() => { const u = __u.${id}, D = u.sim.drive, T = __G.war.ground.sim.hAt, s = __spots.${id}, yaw = u.sim.yaw, fx = -Math.sin(yaw), fz = -Math.cos(yaw);
    const grade = (T(u.sim.p[0] + fx * 3, u.sim.p[2] + fz * 3) - T(u.sim.p[0] - fx * 3, u.sim.p[2] - fz * 3)) / 6, rx = Math.cos(yaw), rz = -Math.sin(yaw), cross = (T(u.sim.p[0] + rx * 1.6, u.sim.p[2] + rz * 1.6) - T(u.sim.p[0] - rx * 1.6, u.sim.p[2] - rz * 1.6)) / 3.2;
    return { id: u.mbtType, alive: u.alive, lite: !!u.lite, full: !!D.full, speed: +u.sim.speed.toFixed(3), p: u.sim.p.map(v => +v.toFixed(2)), pitchDeg: +(D.pitch * 57.2958).toFixed(2), rollDeg: +(D.roll * 57.2958).toFixed(2), groundGradeDeg: +(Math.atan(grade) * 57.2958).toFixed(2), trimDeg: +((D.pitch - Math.atan(grade)) * 57.2958).toFixed(2), crossGradeDeg: +(Math.atan(cross) * 57.2958).toFixed(2), relief: s.relief, loads: D.full ? D.sim.wheels[0].map(w => Math.round(w.N / 1e3)) : null, loadsR: D.full ? D.sim.wheels[1].map(w => Math.round(w.N / 1e3)) : null }; })()`;
  for (const id of ['m1a2', 't90m']) {
    // (the camera follows the ground-sim unit, which has x / y / z: its sim keeps p as an array, and following the sim put the
    // camera - and the war's ear - at NaN: every frame then threw in the audio and the view stayed black)
    // the camera 17 m off a flank (right first, then left), with nothing in the line of sight: the ground sim keeps the full
    // drive near the listener
    await h.eval(`(() => { const c = __clearYaw(__u.${id}, [Math.PI / 2, -Math.PI / 2, Math.PI / 2 + 0.25, -Math.PI / 2 - 0.25, Math.PI / 2 - 0.25, -Math.PI / 2 + 0.25], 17, 1.4, 1.1); window.__camC = c; window.__cam = { follow: __u.${id}, yaw: c.yaw, d: 17, h: 1.4, ty: 1.1 }; return c; })()`, `${id}: side camera yaw clear of obstructions`);
    await h.expect(`__camC.clear && __cam.follow === __u.${id}`, `${id}: the side camera sees the hull (no mesh in the line of sight)`);
    await h.wait(2500);
    await h.eval(`(__ff(10), ${read(id)})`, `${id} after 10 s of war time at rest`);
    await h.shot(`${id}-side`);
    await h.eval(`(() => { const c = __clearYaw(__u.${id}, [2.35, -2.35, 2.1, -2.1, 2.6, -2.6], 16, 3.5, 1.1); window.__camC = c; window.__cam = { follow: __u.${id}, yaw: c.yaw, d: 16, h: 3.5, ty: 1.1 }; return c; })()`, `${id}: front-quarter camera yaw clear of obstructions`);
    await h.expect(`__camC.clear && __cam.follow === __u.${id}`, `${id}: the front-quarter camera sees the hull`);
    await h.wait(1500);
    await h.shot(`${id}-front-quarter`);
    await h.eval(`(__ff(3), ${read(id)})`, `${id} 3 s later`);
    await h.expect(`${read(id)}.full && __u.${id}.alive && Math.abs(__u.${id}.sim.speed) < 0.05`, `${id}: at rest on the full track drive`);
    await h.expect(`Math.abs(${read(id)}.trimDeg) < 0.6`, `${id}: hull pitch within 0.6 deg of the ground's own grade (before the preload fix: M1A2 +1.96, T-90M +1.71 on flat ground)`);
    await h.expect(`(r => Math.abs(Math.abs(r.rollDeg) - Math.abs(r.crossGradeDeg)) < 0.6)(${read(id)})`, `${id}: hull roll within 0.6 deg of the ground's cross grade under the tracks`);
  }
}
