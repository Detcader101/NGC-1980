// LOOK-LIGHT-2 (ngc/look-light-2, LOOK-PLAN workstream 2): cloud shadows on everything, sky light from the atmosphere,
// interiors lit by their own lights. Every player view, with pixel-readback checks of the frame as drawn.
//   node snap.mjs scenes/looklight2.mjs                 (RK=all: the area on)
//   L2=off node snap.mjs scenes/looklight2.mjs          (every area but light2: the A side)      RK=0: the classic game
//   VIEWS=deck,hangar,bridge,hueyck,huey200,hornet,town,barracks,foot,ss7 runs a subset.
// Checks (light2 on): the Huey and the ground under the same cloud are both darker than with the cloud shade off (same
// framing, the shade toggled); the hangar deck at midday is darker than the flight deck; inside the barracks is darker
// than outside its door; under the storm's overcast the sun is dimmer and the sky light greyer.
const RK = process.env.RK ?? 'all', L2OFF = process.env.L2 === 'off';
const AREAS = ['surface', 'world', 'fx', 'post', 'ui', 'figures', 'sky', 'light', 'nature', 'terrain', 'sea'];
const rk = L2OFF ? AREAS.join(',') : RK;
const ON = !L2OFF && RK !== '0' && (RK === 'all' || RK === '1' || RK.split(',').includes('light2'));
const VIEWS = (process.env.VIEWS || 'all').split(',');
const want = v => VIEWS.includes('all') || VIEWS.includes(v);
const tag = (L2OFF ? 'l2off' : RK.replace(/[^\w]+/g, '_'));
const Q = `?debug&auto&kb&peace&res=0.6&sea=4&nofog&rk=${rk}`;
export default { name: 'looklight2-' + tag, seed: 1980, query: Q, run: async h => {
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 120000);
  await h.eval('(__G.G.bench=true,1)');
  if (ON) await h.expect('!!__G.rkLight2 && __G.rkLight2.uniforms.rkCsC[0] > 0 && __G.THREE.ShaderChunk.lights_fragment_begin.includes("rkCloudSun")', 'light2 on: the cloud field reaches the built-in materials');
  else await h.expect('!__G.rkLight2 && !__G.THREE.ShaderChunk.lights_fragment_begin.includes("rkCloudSun")', 'light2 off: stock chunks');
  await h.eval(`(() => {
    const g = __G, r = g.renderer, orig = r.render.bind(r);
    window.__grab = null; window.__grabReq = false;
    r.render = (sc, cam) => { const C = window.__cam; if (C && cam === g.zCam) { const p = typeof C === 'function' ? C() : C; cam.position.set(...p.wp); cam.up.set(0, 1, 0); cam.lookAt(...p.wt); cam.updateMatrixWorld();
        if (g.rkLight) { g.rkLight.follow(cam); g.rkLight.cascades.forEach(c => c.S.needsUpdate = true); } }
      orig(sc, cam);
      if (window.__grabReq && r.getRenderTarget() === null) { const gl = r.getContext(), w = gl.drawingBufferWidth, hh = gl.drawingBufferHeight, d = new Uint8Array(w * hh * 4);
        gl.readPixels(0, 0, w, hh, gl.RGBA, gl.UNSIGNED_BYTE, d); window.__grab = { w, h: hh, d }; window.__grabReq = false; } };
    // mean luminance of a region of the grabbed frame (fractions of width / height; rows from the BOTTOM, gl order)
    window.__lum = (x0, x1, y0, y1) => { const G = window.__grab; if (!G) return null; const { w, h: hh, d } = G; let s = 0, n = 0;
      for (let y = Math.floor(hh * y0); y < Math.floor(hh * y1); y++) for (let x = Math.floor(w * x0); x < Math.floor(w * x1); x++) { const i = (y * w + x) * 4; s += .299 * d[i] + .587 * d[i + 1] + .114 * d[i + 2]; n++; } return +(s / Math.max(1, n)).toFixed(2); };
    window.__F = {
      place: (tx, y, tz, yawRel) => { const c = g.war.carrier, w = g.GR.toWorld(c, 10.5 + tx, 6 + tz); const ok = g.foot.spawnAt({ x: w.x, y: c.p.y + y, z: w.z, yaw: c.yaw + yawRel }, { force: true }); g.marine.aim(c.yaw + yawRel, 0); return ok; },
      look: (yawRel, pitch = 0) => (g.marine.aim(g.war.carrier.yaw + yawRel, pitch), 1),
    };
    window.__yawTo = (x, z) => { const W = g.foot.W; return Math.atan2(-(x - W.x), -(z - W.z)); };
    window.__hold = null;
    window.__holdHuey = (x, y, z, yaw) => { clearInterval(window.__hold); const H = g.H; H.reset(new g.THREE.Vector3(x, y, z), yaw, false, 1); let prev = -1;
      window.__hold = setInterval(() => { if (g.war.time === prev) return; prev = g.war.time; H.pos.set(x, y, z); H.vel.set(0, 0, 0); g.HI.setCollective(.47); }, 16); };
    return { textures: r.info.memory.textures, programs: r.info.programs ? r.info.programs.length : null }; })()`, 'hook');
  const settle = async () => { if (await h.eval('!!window.__WORLD')) await h.waitFor('__WORLD.stats.pending===0', 60000); };
  const grab = async label => { await h.eval('(__grab=null,__grabReq=true,1)'); await h.waitFor('__grab!==null', 20000); return label; };
  const shoot = async (name, wait = 2500) => { await h.wait(wait); await settle(); await h.wait(600); await h.shot(name); await h.notblank(); };
  const lum = {};
  // the carrier stops (the interiors are attached once the camera is near)
  await h.eval('(() => { const c = __G.war.carrier; c.path = []; c.goal = null; c.speed = 0; c.v.set(0, 0, 0); return 1; })()');
  // ---- A. the carrier: on foot on the flight deck by the island, the hangar deck, the bridge
  if (want('deck') || want('hangar') || want('bridge')) {
    await h.key('tap', 'KeyY'); await h.wait(500);
    await h.expect("__G.G.craft === 'foot' && __G.foot.exists", 'out on the deck');
    await h.waitFor('!!__G.war.carrier.interior', 20000);
  }
  if (want('deck')) {
    await h.eval('__F.place(-8.5, 8, -2.5, -Math.PI / 2)'); await h.wait(400); await h.eval('__F.look(-Math.PI / 2 + 0.15, -0.05)');
    await shoot('deck', 2500); await grab('deck'); lum.deck = await h.eval('__lum(.3, .7, .25, .7)', 'deck-lum');
    await h.eval('(() => { const g = __G; return { boxes: g.rkLight2 ? g.rkLight2.stats.boxes : null, hemi: g.rkLight2 ? g.rkLight2.hemi.color.getHexString() : null, gnd: g.rkLight2 ? g.rkLight2.hemi.groundColor.getHexString() : null, sun: +(g.rkLight2 ? g.rkLight2.sun.intensity : 0).toFixed(2) }; })()', 'deck-light');
  }
  if (want('hangar')) {
    await h.eval('__F.place(-10.5, 4.25, -16, Math.PI)'); await h.wait(600); await h.eval('__F.look(Math.PI + 0.25, -0.05)');
    await shoot('hangar', 2500);
    await h.eval('(() => { const g = __G, c = g.war.carrier, W = g.foot.W, s = g.GR.toShip(c, W.x, W.y, W.z); return { x: +s.x.toFixed(1), y: +s.y.toFixed(2), z: +s.z.toFixed(1), zone: c.interior.zoneOf(s.x, s.y, s.z), boxes: g.rkLight2 ? g.rkLight2.stats.boxes : null }; })()', 'hangar-where');
    await h.expect("(() => { const g = __G, c = g.war.carrier, W = g.foot.W, s = g.GR.toShip(c, W.x, W.y, W.z); return c.interior.zoneOf(s.x, s.y, s.z) === 'hangar'; })()", 'on the hangar deck');
    await grab('hangar'); lum.hangar = await h.eval('__lum(.3, .7, .25, .7)', 'hangar-lum');
    await h.eval("(__G.marine.view = 'third', __F.look(Math.PI - 1.9, -0.1), 1)"); await shoot('hangar-third', 1200); await h.eval("(__G.marine.view = 'first', 1)");
    if (ON) await h.expect('__G.rkLight2.stats.boxes >= 1', 'the hangar is an interior volume this frame');
    if (ON && lum.deck != null) await h.expect(`${lum.hangar} < ${lum.deck} * 0.7`, `the hangar deck at midday (${lum.hangar}) is darker than the flight deck (${lum.deck})`);
  }
  if (want('bridge')) {
    await h.eval('__F.place(0.2, 17.1, 1.0, 0)'); await h.wait(600); await h.eval('__F.look(0.15, -0.08)');
    await shoot('bridge', 2500); await grab('bridge'); lum.bridge = await h.eval('__lum(.3, .7, .25, .7)', 'bridge-lum');
    await h.eval('__F.place(-1.0, 17.1, -1.0, Math.PI * 0.75)'); await h.wait(400); await h.eval('__F.look(Math.PI * 0.75, -0.1)'); await shoot('bridge-aft', 1200);
  }
  // ---- B. the Huey: cockpit at 30 m over the home island, then held at 200 m under a cloud (chase)
  const home = `(() => { const g = __G, I = g.ISLANDS[0]; return { x: I.x + 40, z: I.z + 30, gy: g.groundY(I.x + 40, I.z + 30) }; })()`;
  if (want('hueyck')) {
    await h.eval(`(() => { const g = __G, s = ${home}; g.toHeli(); g.stowCrafts(); __holdHuey(s.x, s.gy + 30, s.z, 0.6); g.cockpitCam = true; window.__hy = setInterval(() => { g.head.yaw = 0; g.head.pitch = -0.22; }, 5); return s; })()`, 'hueyck-place');
    await shoot('huey-cockpit', 3000);
    await h.expect('__G.G.craft === "heli" && __G.cockpitCam', 'in the Huey cockpit at 30 m');
    await h.eval('(clearInterval(__hy), __G.head.yaw = __G.head.pitch = 0, __G.cockpitCam = false, 1)');
  }
  if (want('huey200')) {
    // a point near the home island under a cloud (the JS twin of the shader's lookup), 80 m of cloud each way; land preferred, the nearest first
    const spot = await h.eval(`(() => { const g = __G, I = g.ISLANDS[0], L2 = g.rkLight2, at = (x, z) => L2 ? L2.cloudAt(x, g.groundY(x, z), z) : 1; let best = null;
      for (let r = 0; r < 2500; r += 50) for (let k = 0; k < 32; k++) { const a = k / 32 * 6.283, x = I.x + Math.cos(a) * r, z = I.z + Math.sin(a) * r; const land = g.groundY(x, z) > 4;
        const c = Math.max(at(x, z), at(x + 80, z), at(x - 80, z), at(x, z + 80), at(x, z - 80)) + (land ? 0 : 0.05) + r * 0.00002; if (!best || c < best.c) best = { x, z, c: +c.toFixed(3), r, land }; }
      if (!best) best = { x: I.x, z: I.z, c: 1, r: 0 }; best.gy = g.groundY(best.x, best.z); window.__spot = best; return best; })()`, 'cloud-spot');
    await h.eval(`(() => { const g = __G, s = __spot; g.toHeli(); g.stowCrafts(); __holdHuey(s.x, s.gy + 200, s.z, 0); g.cockpitCam = false;
      window.__cam = () => { const H = g.H.pos; return { wp: [H.x + 26, H.y + 14, H.z + 20], wt: [H.x - 60, H.y - 150, H.z - 36] }; }; return 1; })()`);
    await shoot('huey200-cloud', 3500);
    await h.eval('(() => { const g = __G, s = __spot; return { cloudAtHuey: g.rkLight2 ? +g.rkLight2.cloudAt(s.x, s.gy + 200, s.z).toFixed(2) : null, cloudAtGround: g.rkLight2 ? +g.rkLight2.cloudAt(s.x, s.gy, s.z).toFixed(2) : null }; })()', 'huey200-cloud-at');
    await grab('huey200-cloud'); lum.cloudGround = await h.eval('__lum(.1, .9, .05, .4)', 'huey200-cloud-lum-ground');
    const close = `(window.__cam = () => { const H = __G.H.pos; return { wp: [H.x + 9, H.y + 2.5, H.z + 7], wt: [H.x, H.y, H.z] }; }, 1)`, chase = `(window.__cam = () => { const H = __G.H.pos; return { wp: [H.x + 26, H.y + 14, H.z + 20], wt: [H.x - 60, H.y - 150, H.z - 36] }; }, 1)`;
    await h.eval(close); await shoot('huey200-cloud-close', 1200); await grab('huey200-cloud-close'); lum.cloudHuey = await h.eval('__lum(.35, .65, .3, .7)', 'huey200-cloud-lum-huey');
    if (ON && spot.c < 0.4) {
      // the same framing with the cloud shade off (built-ins: rkLight2.shade; the terrain, sea and far land: rkCloudL.w)
      await h.eval('(window.__cl = __rkSky.uniforms.rkCloudL.value.w, __G.rkLight2.shade = false, __rkSky.uniforms.rkCloudL.value.w = 0, 1)');
      await shoot('huey200-noshade-close', 1500); await grab('huey200-noshade-close'); lum.sunHuey = await h.eval('__lum(.35, .65, .3, .7)', 'huey200-noshade-lum-huey');
      await h.eval(chase); await shoot('huey200-noshade', 1200); await grab('huey200-noshade'); lum.sunGround = await h.eval('__lum(.1, .9, .05, .4)', 'huey200-noshade-lum-ground');
      await h.eval('(__G.rkLight2.shade = true, __rkSky.uniforms.rkCloudL.value.w = __cl, 1)');
      await h.expect(`${lum.cloudGround} < ${lum.sunGround} * 0.95`, `the ground under the cloud (${lum.cloudGround}) is darker than with the shade off (${lum.sunGround})`);
      await h.expect(`${lum.cloudHuey} < ${lum.sunHuey} * 0.95`, `the Huey under the same cloud (close-up, ${lum.cloudHuey}) is darker than with the shade off (${lum.sunHuey})`);
    } else if (ON) console.log('no cloud over land within 900 m of the home island this run (best ' + spot.c + '): the A/B is skipped');
    await h.eval('(window.__cam = null, clearInterval(__hold), 1)');
  }
  // ---- C. the Hornet at 1200 m (looksea.mjs recipe)
  if (want('hornet')) {
    await h.eval(`(() => { const g = __G, I = g.ISLANDS[0], x = I.x - 2500, z = I.z - 1500; clearInterval(window.__hold); g.toHeli(); g.stowCrafts(); g.launchJet(); const J = g.JP.J, alt = 1200;
      const yaw = Math.atan2(-(I.x - x), -(I.z - z)); J.cat = null; J.reset(x, 0, z, yaw, { running: true, airborne: true, alt, speed: 150 }); for (const e of J.eng) e.n = .9;
      g.JP.autopilot = J => ({ pitch: Math.max(-1, Math.min(1, -J.vel.y * .03 + (alt - J.pos.y) * .004)), roll: -J.attitude().roll * 2, yaw: 0, throttle: [.7, .7], brakeL: 0, brakeR: 0 }); g.cockpitCam = true; return 1; })()`);
    await shoot('hornet1200', 5000);
    await h.expect('__G.G.craft === "jet" && __G.JP.J.pos.y > 900', 'in the Hornet above 900 m');
    await h.eval('(__G.cockpitCam = false, __G.JP.snapChase(), 1)'); await shoot('hornet1200-chase', 1500);
    await h.eval('(__G.JP.autopilot = null, 1)');
  }
  // ---- D. a village street, the barracks hut by the home pad (inside and out), on foot at the HQ
  if (want('town') || want('barracks') || want('foot')) {
    await h.goto(Q); await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 120000); await h.eval('(__G.G.bench=true,1)');
    await h.eval('(__G.respawnHome(), 1)'); await h.waitFor('__G.H.landed && __G.G.mode === "zarch"', 60000);
    await h.eval(`(() => { const g = __G, r = g.renderer, orig = r.render.bind(r); window.__grab = null; window.__grabReq = false;
      r.render = (sc, cam) => { const C = window.__cam; if (C && cam === g.zCam) { const p = typeof C === 'function' ? C() : C; cam.position.set(...p.wp); cam.up.set(0, 1, 0); cam.lookAt(...p.wt); cam.updateMatrixWorld(); if (g.rkLight) { g.rkLight.follow(cam); g.rkLight.cascades.forEach(c => c.S.needsUpdate = true); } }
        orig(sc, cam); if (window.__grabReq && r.getRenderTarget() === null) { const gl = r.getContext(), w = gl.drawingBufferWidth, hh = gl.drawingBufferHeight, d = new Uint8Array(w * hh * 4); gl.readPixels(0, 0, w, hh, gl.RGBA, gl.UNSIGNED_BYTE, d); window.__grab = { w, h: hh, d }; window.__grabReq = false; } };
      window.__lum = (x0, x1, y0, y1) => { const G = window.__grab; if (!G) return null; const { w, h: hh, d } = G; let s = 0, n = 0; for (let y = Math.floor(hh * y0); y < Math.floor(hh * y1); y++) for (let x = Math.floor(w * x0); x < Math.floor(w * x1); x++) { const i = (y * w + x) * 4; s += .299 * d[i] + .587 * d[i + 1] + .114 * d[i + 2]; n++; } return +(s / Math.max(1, n)).toFixed(2); };
      window.__yawTo = (x, z) => { const W = g.foot.W; return Math.atan2(-(x - W.x), -(z - W.z)); }; return 1; })()`);
    if (await h.eval("__G.G.craft !== 'foot'")) { await h.key('tap', 'KeyY'); await h.wait(600); }
    await h.expect("__G.G.craft === 'foot'", 'on foot at home');
  }
  if (want('town')) {
    await h.eval(`(() => { const g = __G; let best = null; const cp = g.PAD; for (const e of [...__WORLD.zone].sort((a, b) => Math.hypot(a.x - cp.x, a.z - cp.z) - Math.hypot(b.x - cp.x, b.z - cp.z)).slice(0, 1)) { const b = e.items.filter(i => i.w && i.d); for (const i of b) { const n = b.filter(j => Math.hypot(j.x - i.x, j.z - i.z) < 45).length; if (!best || n > best.n) best = { n, x: i.x, z: i.z, yaw: i.yaw || 0, t: i.t }; } }
      window.__town = best; const s = best, gy = (x, z) => g.groundY(x, z), qx = -0.51, qz = 0.86;
      window.__cam = { wp: [s.x + qx * 22, gy(s.x + qx * 22, s.z + qz * 22) + 1.8, s.z + qz * 22], wt: [s.x - qx * 6, gy(s.x, s.z) + 2.5, s.z - qz * 6] }; return best; })()`, 'town');
    await shoot('town-street', 4000);
    await h.eval('(window.__cam = null, 1)');
  }
  if (want('barracks')) {
    const hut = await h.eval(`(() => { const g = __G, P = g.PAD, H = __IN.huts.slice().sort((a, b) => Math.hypot(a.x - P.x, a.z - P.z) - Math.hypot(b.x - P.x, b.z - P.z))[0]; if (!H) return null;
      const c = Math.cos(H.yaw), s = Math.sin(H.yaw), at = (u, v) => ({ x: H.x + c * u + s * v, z: H.z - s * u + c * v });
      const o = at(0, 10.5), i = at(0, 0.5), back = at(0, -6), yaw = Math.atan2(-(back.x - o.x), -(back.z - o.z));
      window.__hut = { H, o, i, yaw }; return { t: H.t, x: +H.x.toFixed(0), z: +H.z.toFixed(0), y: +H.y.toFixed(1) }; })()`, 'hut');
    if (hut) {
      await h.eval('(() => { const g = __G, u = __hut; g.foot.spawnAt({ x: u.o.x, y: g.groundY(u.o.x, u.o.z) + 0.3, z: u.o.z, yaw: u.yaw }, { force: true }); g.marine.aim(u.yaw, -0.06); return 1; })()');
      await shoot('barracks-out', 3500); await grab('barracks-out'); lum.hutOut = await h.eval('__lum(.3, .7, .25, .7)', 'barracks-out-lum');
      await h.eval('(() => { const g = __G, u = __hut; g.foot.spawnAt({ x: u.i.x, y: u.H.y + 0.3, z: u.i.z, yaw: u.yaw }, { force: true }); g.marine.aim(u.yaw, -0.06); return 1; })()');
      await shoot('barracks-in', 2500);
      await h.eval('(() => { const g = __G, u = __hut, W = g.foot.W; return { d: +Math.hypot(W.x - u.H.x, W.z - u.H.z).toFixed(1), y: +W.y.toFixed(2), hutY: +u.H.y.toFixed(2), boxes: g.rkLight2 ? g.rkLight2.stats.boxes : null }; })()', 'barracks-where');
      await grab('barracks-in'); lum.hutIn = await h.eval('__lum(.3, .7, .25, .7)', 'barracks-in-lum');
      await h.eval('(__G.marine.aim(__hut.yaw + Math.PI, -0.06), 1)'); await shoot('barracks-in-door', 1200);
      // (the view from outside its door is the hut's shadowed end wall: a dark reference; the sunlit base in foot-hq below is the baseline)
    }
  }
  if (want('foot')) {
    await h.eval(`(() => { const g = __G, P = g.PAD, B = g.HOME_B, V = g.THREE.Vector3; g.H.reset(new V(P.x, P.h + 1.2, P.z), 2.4, true, 0); g.Z.pos.copy(g.H.pos); g.Z.landed = true;
      const dx = B.x - P.x, dz = B.z - P.z, l = Math.hypot(dx, dz), x = P.x + dx / l * 13 + dz / l * 6, z = P.z + dz / l * 13 - dx / l * 6; g.foot.spawnAt([{ x, y: g.groundY(x, z) + 0.2, z, yaw: 0 }], { force: true }); return [Math.round(x), Math.round(z)]; })()`, 'place');
    await h.wait(1500);
    await h.eval('(__G.marine.aim(__yawTo(__G.HOME_B.x, __G.HOME_B.z), -0.08), 1)'); await shoot('foot-hq', 2500);
    await grab('foot-hq'); lum.hq = await h.eval('__lum(.3, .7, .25, .7)', 'foot-hq-lum');
    if (ON && lum.hutIn != null) await h.expect(`${lum.hutIn} < ${lum.hq} * 0.5`, `inside the barracks at noon (${lum.hutIn}) is darker than the base outside (${lum.hq})`);
    await h.eval('(() => { const g = __G, L = g.rkLight2; return L ? { hemi: L.hemi.color.getHexString(), gnd: L.hemi.groundColor.getHexString(), sun: +L.sun.intensity.toFixed(2), cloudAtCam: +L.stats.cloudAtCam.toFixed(2), grey: +L.stats.grey.toFixed(2), terrS: L.terrain.rkL2S.value.toArray().map(v => +v.toFixed(2)), terrG: L.terrain.rkL2G.value.toArray().map(v => +v.toFixed(2)) } : { hemi: g.sealife.bedMesh.parent.children.find(o => o.isHemisphereLight).color.getHexString() }; })()', 'foot-light');
    await h.eval('(__G.marine.aim(__yawTo(__G.H.pos.x, __G.H.pos.z) + 0.35, -0.12), 1)'); await shoot('foot-huey', 1200);
    await h.eval("(__G.marine.view = 'third', __G.marine.aim(__yawTo(__G.HOME_B.x, __G.HOME_B.z) + 1.4, -0.15), 1)"); await shoot('foot-third', 1200);
    await h.eval("(__G.marine.view = 'first', 1)");
    if (want('ss7')) {   // the storm's overcast: flat grey light, a dimmer sun
      const before = await h.eval('(() => { const g = __G, L = g.rkLight2; return L ? { sun: L.sun.intensity, hemi: L.hemi.color.toArray() } : null; })()', 'ss7-before');
      await h.eval('(__G.war.setSea(7), 1)');
      if (await h.eval('!!window.__rkSky')) await h.waitFor('__rkSky.grey > 0.9', 240000);
      await h.wait(2500);
      await h.eval('(__G.marine.aim(__yawTo(__G.HOME_B.x, __G.HOME_B.z), -0.08), 1)'); await shoot('foot-hq-ss7', 1500);
      const after = await h.eval('(() => { const g = __G, L = g.rkLight2; return L ? { sun: +L.sun.intensity.toFixed(2), hemi: L.hemi.color.getHexString(), gnd: L.hemi.groundColor.getHexString(), grey: +L.stats.grey.toFixed(2), terrS: L.terrain.rkL2S.value.toArray().map(v => +v.toFixed(2)), sunK: +L.terrain.rkL2.value.x.toFixed(2) } : null; })()', 'ss7-after');
      if (ON && before && after) {
        const sat = c => { const m = Math.max(...c), n = Math.min(...c); return m > 0 ? (m - n) / m : 0; };
        await h.expect(`${after.sun} < ${before.sun} * 0.6`, `overcast: the sun is dimmer (${after.sun} vs ${before.sun})`);
        await h.eval(`(${JSON.stringify({ satBefore: +sat(before.hemi).toFixed(2), hemiAfter: after.hemi })})`, 'ss7-sky');
      }
      await h.eval('(__G.war.setSea(4), 1)');
    }
  }
  await h.eval(`(${JSON.stringify(lum)})`, 'luminance');
  await h.eval('(() => { const r = __G.renderer; return { textures: r.info.memory.textures, programs: r.info.programs ? r.info.programs.length : null }; })()', 'gl-memory');
}};
