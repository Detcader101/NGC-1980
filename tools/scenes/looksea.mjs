// LOOK-SEA (ngc/look-sea-2): the ocean from every player height, with the checks that matter.
//   RK=all node snap.mjs scenes/looksea.mjs      (RK=0 classic; SEA=off|low|high -> &rksea=: SEA=off is the kit water A/B)
//   VIEWS=huey30,sun200,... runs a subset.
// Scripted views (the camera is set at render time, rkworld.mjs / depthsky.mjs pattern; the Huey is held over the shot
// point so the terrain streams there): the Huey at 30 / 200 m over open water, the Hornet height, towards the sun low and
// at 200 m (the glitter path, checked against the sun's screen position from a pixel readback), the carrier's wake, the
// shore, sea states 1 and 7. Then the real player views: the Huey cockpit at 30 m, the Hornet cockpit at 1200 m, on foot on
// the carrier deck looking out, on foot at the beach, and under water (Snell's window).
const RK = process.env.RK ?? 'all', SEA = process.env.SEA ?? '';
const VIEWS = (process.env.VIEWS || 'all').split(',');
const want = v => VIEWS.includes('all') || VIEWS.includes(v);
const tag = RK.replace(/[^\w]+/g, '_') + (SEA ? '-sea' + SEA : '');
const seaOn = RK !== '0' && SEA !== 'off' && (RK === 'all' || RK === '1' || RK.split(',').includes('sea'));
export default { name: 'looksea-' + tag, seed: 1980, query: `?debug&auto&kb&peace&chase&res=0.6&sea=4&nofog&rk=${RK}${SEA ? '&rksea=' + SEA : ''}`, run: async h => {
  await h.waitFor("window.__G && __G.G.state==='play'", 60000);
  await h.eval('(__G.G.bench=true,1)');
  await h.eval(`(() => {
    const g = __G, r = g.renderer, orig = r.render.bind(r), T = g.THREE, a = new T.Vector3(), b = new T.Vector3();
    const W = (u, l, out) => { const c = Math.cos(u.yaw), s = Math.sin(u.yaw); return out.set(u.p.x + l[0] * c + l[2] * s, u.p.y + l[1], u.p.z - l[0] * s + l[2] * c); };
    window.__grab = null; window.__grabReq = false;
    r.render = (sc, cam) => { const C = window.__cam; if (C && cam === g.zCam) { if (C.u) { W(C.u, C.p, a); W(C.u, C.t, b); } else { a.set(...C.wp); b.set(...C.wt); }
      cam.position.copy(a); cam.up.set(0, 1, 0); cam.lookAt(b); cam.updateMatrixWorld(); } orig(sc, cam);
      // the frame as drawn to the canvas (the last pass to the default framebuffer: the post's output, or the scene)
      if (window.__grabReq && r.getRenderTarget() === null) { const gl = r.getContext(), w = gl.drawingBufferWidth, hh = gl.drawingBufferHeight, d = new Uint8Array(w * hh * 4);
        gl.readPixels(0, 0, w, hh, gl.RGBA, gl.UNSIGNED_BYTE, d); window.__grab = { w, h: hh, d }; window.__grabReq = false; } };
    clearInterval(window.__hold);
    window.__shotAt = (C) => { window.__cam = C; if (C.u) W(C.u, C.p, a); else a.set(...C.wp); const H = g.H, y = Math.max(a.y + (C.hover ?? 40), g.groundY(a.x, a.z) + 30); H.reset(a.clone().setY(y), C.yaw || 0, false, 1); g.cockpitCam = false;
      clearInterval(window.__hold); let prev = -1; window.__hold = setInterval(() => { if (g.war.time === prev) return; prev = g.war.time; H.pos.set(a.x, y, a.z); H.vel.set(0, 0, 0); g.HI.setCollective(.47); }, 16); };
    // open, deep water: the first point on a ring round the home island that is 30 m+ deep with deep water all round
    window.__open = (() => { const I = g.ISLANDS[0]; for (let r = I.r * 2; r < 3000; r += 60) for (let k = 0; k < 24; k++) { const an = k / 24 * 6.283, x = I.x + Math.cos(an) * r, z = I.z + Math.sin(an) * r;
      let ok = true; for (let j = 0; j < 8 && ok; j++) ok = g.terrainH(x + Math.cos(j * .785) * 500, z + Math.sin(j * .785) * 500) < -25; if (ok && g.terrainH(x, z) < -30) return [x, z]; } return [I.x - 1500, I.z - 1500]; })();
    window.__sunDir = () => g.sealife.bedMesh.parent.children.find(o => o.isDirectionalLight).position.clone().normalize();
    // the sun's screen x (0..1) for the camera as it renders now
    window.__sunX = () => { const cam = g.zCam, p = __sunDir().multiplyScalar(1e5).add(cam.position).project(cam); return { x: (p.x + 1) / 2, y: (1 - p.y) / 2, z: p.z }; };
    // glitter: the brightest column band of the lower part of the frame vs the sun's column; far water: the horizontal
    // pixel-to-pixel luminance difference in a band (aliasing shows as a high value)
    window.__analyse = (yFrom, yTo, sunX) => { const G = window.__grab; if (!G) return null; const { w, h, d } = G, y0 = Math.floor(h * yFrom), y1 = Math.floor(h * yTo), col = new Float64Array(w); let grad = 0, n = 0;
      for (let y = y0; y < y1; y++) for (let x = 0; x < w; x++) { const i = (y * w + x) * 4, l = .299 * d[i] + .587 * d[i + 1] + .114 * d[i + 2]; col[x] += l; if (x) { const j = i - 4; grad += Math.abs(l - (.299 * d[j] + .587 * d[j + 1] + .114 * d[j + 2])); n++; } }
      const win = Math.max(1, Math.round(w * .035)), band = new Float64Array(w); let best = 0, bx = 0; for (let x = 0; x < w; x++) { let s = 0, k = 0; for (let u = x - win; u <= x + win; u++) if (u >= 0 && u < w) { s += col[u]; k++; } band[x] = s / k / (y1 - y0); if (band[x] > best) { best = band[x]; bx = x; } }
      const sorted = Array.from(band).sort((p, q) => p - q), med = sorted[w >> 1];
      return { w, h, peakX: +(bx / w).toFixed(3), peak: +best.toFixed(1), median: +med.toFixed(1), ratio: +(best / Math.max(1, med)).toFixed(3), sunX: sunX == null ? null : +sunX.toFixed(3), dx: sunX == null ? null : +Math.abs(bx / w - sunX).toFixed(3), grad: +(grad / Math.max(1, n)).toFixed(2) }; };
    return 1; })()`);
  await h.eval('window.__open', 'open-sea point');
  const terr = `(__G.sealife.bedMesh.parent.children.find(o => o.isMesh && o.material && o.material.defines && 'RK_WORLD' in o.material.defines) || { material: { defines: {} } }).material`;
  if (seaOn) {
    await h.expect(`!!__G.terrainUni.rkSeaT && 'RK_SEA' in ${terr}.defines && /rkOcean\\(/.test(${terr}.fragmentShader)`, 'sea on: the wave tile and the RK_SEA terrain shader');
    if (await h.eval('!!window.__rkSky')) await h.expect(`/rkFarSeaC\\(vec3 v, vec3 hor, vec3 p\\)\\{\\s*float nv/.test(__rkSky.materials.high.fragmentShader)`, 'sea + sky on: the dome draws the far sea on the same model (with clouds)');
  } else await h.expect(`!__G.terrainUni.rkSeaT && !('RK_SEA' in ${terr}.defines)`, 'sea off: no wave tile, the classic / kit water shader');
  // ALBATROSS under way from the start (naval.mjs pattern), so the wake has built up by the carrier views
  await h.eval(`(() => { const c = __G.war.carrier; c.speed = 5.5; const fx = -Math.sin(c.yaw), fz = -Math.cos(c.yaw); __G.war.orderCarrier(c.p.x + fx * 3000, c.p.z + fz * 3000); return [c.p.x, c.p.z, c.yaw]; })()`, 'carrier under way');
  const settleWorld = async () => { if (await h.eval('!!window.__WORLD')) await h.waitFor('__WORLD.stats.pending===0', 60000); };
  const view = async (name, camExpr, settle = 2500) => {
    if (!want(name)) return false;
    await h.eval(`(__shotAt(${camExpr}),1)`);
    await h.wait(settle); await settleWorld(); await h.wait(900);
    await h.shot(name); await h.notblank();
    return true;
  };
  // a readback of the frame as drawn, analysed: rows are counted from the BOTTOM (gl), yFrom..yTo of the height
  const analyse = async (label, yFrom, yTo, withSun) => {
    await h.eval('(__grab=null,__grabReq=true,1)'); await h.waitFor('__grab!==null', 20000);
    return h.eval(`__analyse(${yFrom},${yTo},${withSun ? '__sunX().x' : 'null'})`, label);
  };
  const O = 'const [x, z] = __open, L = __sunDir(), ax = -L.x, az = -L.z';   // ax/az: away from the sun (sun behind)
  // the Huey at 30 m and 200 m over open sea, sun behind and to the side (the old "fish scale" view)
  await view('huey30', `(() => { ${O}; return { wp: [x, 30, z], wt: [x + ax * 200 + az * 60, 0, z + az * 200 - ax * 60] }; })()`);
  if (await view('huey200', `(() => { ${O}; return { wp: [x, 200, z], wt: [x + ax * 900 + az * 300, 0, z + az * 900 - ax * 300] }; })()`)) await analyse('huey200-far-band', .45, .6, false);
  await view('huey200down', `(() => { ${O}; return { wp: [x, 200, z], wt: [x + ax * 120, 0, z + az * 120] }; })()`);
  // the jet's height, looking out over the sea towards the islands
  if (await view('jet1200', `(() => { ${O}; const I = __G.ISLANDS[0], dx = x - I.x, dz = z - I.z, k = 3000 / Math.hypot(dx, dz); return { wp: [x, 1200, z], wt: [x + dx * k, 0, z + dz * k], hover: -400 }; })()`, 4000)) await analyse('jet1200-far-band', .45, .6, false);
  // towards the sun, low and at 200 m: the glitter path must sit under the sun
  if (await view('seasun', `(() => { ${O}; return { wp: [x, 14, z], wt: [x - ax * 100, 0, z - az * 100] }; })()`)) {
    const a = await analyse('seasun-glitter', .1, .48, true);
    await h.expect(`${JSON.stringify(a)}.dx < .12`, 'seasun: the brightest water column is under the sun');
  }
  if (await view('sun200', `(() => { ${O}; return { wp: [x, 200, z], wt: [x - ax * 700, 0, z - az * 700] }; })()`)) {
    const a = await analyse('sun200-glitter', .1, .48, true);
    await h.expect(`${JSON.stringify(a)}.dx < .12`, 'sun200: the glitter path points at the sun');
    await h.expect(`${JSON.stringify(a)}.ratio > 1.1`, 'sun200: there is a glitter path (the sun column is brighter than the median water column)');
  }
  // the carrier from astern and above (wake, bow wave, hull foam), and low off the bow
  await view('carrier', `({ u: __G.war.carrier, p: [-30, 120, 260], t: [0, 0, -40] })`);
  await view('carrierlow', `({ u: __G.war.carrier, p: [70, 26, -110], t: [0, 6, 0] })`);
  // the shoreline: the home island's beach from 40 m
  const shore = `(() => { const g = __G, I = g.ISLANDS[0]; let best = null;
    for (let k = 0; k < 64 && !best; k++) { const ang = k / 64 * 6.283 + 0.8; for (let d = I.r * .4; d < I.r * 2; d += 2) { const x = I.x + Math.cos(ang) * d, z = I.z + Math.sin(ang) * d; if (g.terrainH(x, z) < 0) { if (g.terrainH(x + Math.cos(ang) * 30, z + Math.sin(ang) * 30) < -1.5 && Math.abs(g.terrainH(x - Math.cos(ang) * 14, z - Math.sin(ang) * 14) - 3) < 3) best = { x, z, ang }; break; } } }
    if (!best) best = { x: I.x + I.r, z: I.z, ang: 0 }; return best; })()`;
  await view('shore', `(() => { const b = ${shore}, c = Math.cos(b.ang), s = Math.sin(b.ang); return { wp: [b.x + c * 90 - s * 40, 40, b.z + s * 90 + c * 40], wt: [b.x - s * 20, 0, b.z + c * 20] }; })()`);
  // sea states 1 and 7 from 60 m (4 is the default above)
  for (const ss of [1, 7]) {
    if (!want('ss' + ss)) continue;
    await h.eval(`(__G.war.setSea(${ss}), 1)`);
    if (ss === 7 && await h.eval('!!window.__rkSky')) await h.waitFor('__rkSky.grey > 0.9', 240000);
    await view('ss' + ss, `(() => { ${O}; return { wp: [x, 60, z], wt: [x + ax * 300 + az * 100, 0, z + az * 300 - ax * 100] }; })()`, 3000);
    await view('ss' + ss + 'sun', `(() => { ${O}; return { wp: [x, 60, z], wt: [x - ax * 300, 0, z - az * 300] }; })()`, 1500);
  }
  await h.eval('(__G.war.setSea(4), 1)');
  // ---- the real player views
  const real = async (name, setup, settle = 3000) => {
    if (!want(name)) return;
    await h.eval(`(() => { clearInterval(window.__hold); window.__cam = null; const g = __G; ${setup}; return 1; })()`, name + '-setup');
    await h.wait(settle); await settleWorld(); await h.wait(600);
    await h.shot(name); await h.notblank();
  };
  // the Huey cockpit, hovering at 30 m over open water, sun behind the left shoulder
  await real('hueycockpit', `${O}; const yaw = Math.atan2(-ax, -az) + .6; g.toHeli(); g.stowCrafts(); g.H.reset(new g.THREE.Vector3(x, 30, z), yaw, false, 1); g.cockpitCam = true;
    let prev = -1; window.__hold = setInterval(() => { if (g.war.time === prev) return; prev = g.war.time; g.H.pos.set(x, 30, z); g.H.vel.set(0, 0, 0); g.HI.setCollective(.47); }, 16)`);
  if (want('hueycockpit')) await h.expect('__G.G.craft === "heli" && __G.cockpitCam', 'hueycockpit: in the Huey cockpit');
  // the Hornet cockpit at 1200 m over open water, flying towards the home island (perf/bench.js recipe)
  await real('hornet1200', `${O}; clearInterval(window.__hold); g.toHeli(); g.stowCrafts(); g.launchJet(); const J = g.JP.J, I = g.ISLANDS[0], alt = 1200;
    const yaw = Math.atan2(-(I.x - x), -(I.z - z)); J.cat = null; J.reset(x, 0, z, yaw, { running: true, airborne: true, alt, speed: 150 }); for (const e of J.eng) e.n = .9;
    g.JP.autopilot = J => ({ pitch: Math.max(-1, Math.min(1, -J.vel.y * .03 + (alt - J.pos.y) * .004)), roll: -J.attitude().roll * 2, yaw: 0, throttle: [.7, .7], brakeL: 0, brakeR: 0 }); g.cockpitCam = true`, 5000);
  if (want('hornet1200')) await h.expect('__G.G.craft === "jet" && __G.JP.J.pos.y > 900', 'hornet1200: in the Hornet, above 900 m');
  if (want('hornet1200')) await analyse('hornet1200-far-band', .45, .6, false);
  // on foot on the carrier deck beside the Huey's spot, looking out over the side at the open sea
  await real('deck', `g.JP.autopilot = null; g.toHeli(); g.stowCrafts(); const c = g.war.carrier, s = Math.sin(c.yaw), co = Math.cos(c.yaw), x = g.H.pos.x + co * 9, z = g.H.pos.z - s * 9, y = g.groundY(x, z);
    const yaw = c.yaw + Math.PI / 2; if (!g.foot.spawnAt([{ x, y, z, yaw }], { force: true })) throw Error('could not put the soldier on the deck'); g.crafts.control('foot', 0, 'heli'); g.marine.view = 'first'; g.marine.aim(yaw, -.06)`, 3500);
  if (want('deck')) { await h.eval('(() => { const g = __G, p = new g.THREE.Vector3().setFromMatrixPosition(g.zCam.matrixWorld), c = g.war.carrier.p; return { craft: g.G.craft, y: +p.y.toFixed(1), toCarrier: +Math.hypot(p.x - c.x, p.z - c.z).toFixed(0) }; })()', 'deck-where');
    await h.expect('(() => { const g = __G, p = new g.THREE.Vector3().setFromMatrixPosition(g.zCam.matrixWorld), c = g.war.carrier.p; return g.G.craft === "foot" && Math.hypot(p.x - c.x, p.z - c.z) < 200; })()', 'deck: on foot aboard the carrier'); }
  // on foot at the beach, looking out to sea
  await real('footshore', `const b = ${shore}; g.toHeli(); g.H.reset(new g.THREE.Vector3(b.x - Math.cos(b.ang) * 120, 160, b.z - Math.sin(b.ang) * 120), 0, false, 1); g.HI.setCollective(.45);
    const x = b.x - Math.cos(b.ang) * 6, z = b.z - Math.sin(b.ang) * 6, yaw = Math.atan2(-Math.cos(b.ang), -Math.sin(b.ang));
    g.foot.spawnAt([{ x, y: g.groundY(x, z), z, yaw }], { force: true }); g.crafts.control('foot', 0, g.crafts.active.id); g.marine.view = 'first'; g.marine.aim(yaw, -.1)`, 3500);
  if (want('footshore')) await h.expect('__G.G.craft === "foot" && !__G.sealife.under', 'footshore: on foot at the waterline');
  // under water on a natural shelf (underwater.mjs recipe): Snell's window and the surface from below
  if (want('underwater')) {
    await h.eval(`(() => { const g = __G, I = g.ISLANDS[0]; let spot = null;
      for (let k = 0; k < 16 && !spot; k++) { const ang = k / 16 * 6.283, cx = Math.cos(ang), cz = Math.sin(ang); for (let d = 50; d < I.r * 2.5 && !spot; d += 2) { const x = I.x + cx * d, z = I.z + cz * d, b = g.terrainH(x, z); if (b < -6 && b > -9 && g.terrainH(x + cx * 12, z + cz * 12) < -5 && g.terrainH(x + cx * 30, z + cz * 30) < -6) spot = { x, z, bed: b, yaw: Math.atan2(-cx, -cz) }; } }
      if (!spot) throw Error('No natural underwater shelf found');
      g.toHeli(); g.H.reset(new g.THREE.Vector3(I.x - 100, 140, I.z - 180), 0, false, 1); g.HI.setCollective(.45);
      g.foot.spawnAt({ x: spot.x, y: -1.3, z: spot.z, yaw: spot.yaw }, { force: true }); g.crafts.control('foot', 0, g.crafts.active.id); g.marine.view = 'first'; g.marine.aim(spot.yaw, .35);
      return spot; })()`, 'underwater-spot');
    await h.waitFor('__G.foot.W.swim', 30000);
    await h.key('down', 'KeyC');
    try {
      await h.waitFor('__G.sealife.under && __G.sealife.camDepth > 1.5', 60000);
      await h.wait(2500);
      await h.shot('underwater'); await h.notblank();
      await h.expect('__G.sealife.under && __G.sealife.camDepth > 1.5', "underwater: the camera is under water (the surface from below, Snell's window)");
    } finally { await h.key('up', 'KeyC'); }
  }
  await h.eval('(clearInterval(__hold), window.__cam = null, __G.JP.autopilot = null, 1)');
}};
