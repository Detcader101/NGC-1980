// (ngc/look-sams) The SAMs and the new flares in the real game:
//   1. HORNET vs the SA-2 battery on IRONHOLD: SPOON REST search (S strobe), FAN SONG lock ('2'), the launch off a rail
//      seen from the ground by the launcher, the round from the cockpit, chaff (Delete) against a radar SAM, the end.
//   2. TOMCAT: airborne over the sea, Insert drops ALE-39 flare pairs from under the beavertail, Delete chaff; the
//      RIO's CHAFF / FLARE counters; a TALON's missile decoyed by a Tomcat flare.
//   SAMG_ONLY=hornet|tomcat CHROME_PATH=... node snap.mjs scenes/samgame.mjs
const Q = '?debug&kb&res=0.45';
const ONLY = process.env.SAMG_ONLY || '';
const OVERRIDE = `(() => { if (window.__ovOn) return 1; window.__ovOn = 1; const r = __G.renderer, orig = r.render.bind(r);
  r.render = (s, c) => { const o = window.__ovf ? window.__ovf() : window.__ov; if (o && c === __G.zCam) { c.position.set(o.p[0], o.p[1], o.p[2]); c.lookAt(o.t[0], o.t[1], o.t[2]); c.updateMatrixWorld(); } return orig(s, c); }; return 1; })()`;
// keep only one defence unit of the RUNAWAY's (pred picks it), no gunships, the ships' mounts quiet; the player can't die
const ONLY_UNIT = pred => `(() => { __G.G.bench = true; let keep = null;
  for (const J of __G.ISLANDS) for (const s of J.structs) if (s.kind === 'aa' && s.side === 2) { if (!keep && (${pred})(s)) keep = s; else { s.dead = true; s.mesh.visible = false; } }
  for (const u of __G.war.units) if (u.type === 'gunship') u.dead = true;
  for (const u of __G.war.units) if (u.dims && u.side === 2) for (const g of u.guns) { g.dead = true; g.rebuild = 1e9; g.mesh.visible = false; }
  window.__s = keep; return keep ? [keep.def.type, keep.I.name, Math.round(keep.x), Math.round(keep.y), Math.round(keep.z)] : null; })()`;
const ST = `(() => { const D = __s.def, ud = __s.mesh.userData; return { mode: D.mode, lock: +D.lockT.toFixed(2), los: D.los, d: Math.round(D.d), msl: __G.war.defence.missiles.length, rwr: __G.RWR.threats.map(t => t.kind + (t.locked ? '!' : '')).join(','), rails: ud.launchers ? ud.launchers.map(L => L.state[0]).join('') : '' }; })()`;
export default async function (h) {
  if (!ONLY || ONLY === 'hornet') {
    await h.goto(Q + '&auto');
    await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 30000); await h.wait(500);
    await h.key('tap', 'Digit5'); await h.wait(300);
    await h.eval(OVERRIDE);
    await h.eval(ONLY_UNIT(`s => s.sam === 'sa2' && s.I.name === 'IRONHOLD'`));
    await h.expect('window.__s && __s.def.type === "sa2"', 'IRONHOLD has an SA-2 battery');
    // a Hornet 2.2 km out, 520 m up, flying a straight line that passes 900 m abeam the battery
    await h.eval(`(() => { const s = __s, a = Math.atan2(s.x - __G.ISLANDS.find(I => I.name === 'IRONHOLD').x, s.z - __G.ISLANDS.find(I => I.name === 'IRONHOLD').z) + 0.0, J = __G.JP.J; J.cat = null;
      const ox = s.x + Math.sin(a) * 2200, oz = s.z + Math.cos(a) * 2200, px = -Math.cos(a) * 900, pz = Math.sin(a) * 900, x = ox + px, z = oz + pz;
      window.__alt = Math.max(s.y, 0) + 520; J.reset(x, 0, z, Math.atan2(-(s.x + px - x), -(s.z + pz - z)), { running: true, airborne: true, alt: window.__alt, speed: 170 }); for (const e of J.eng) e.n = 0.9; __G.JP.thr = 0.75; __G.JP.thrSrc = 'kb';
      __G.JP.autopilot = (J, dt) => ({ pitch: Math.max(-1, Math.min(1, (-J.vel.y * 0.03 + (window.__alt - J.pos.y) * 0.004))), roll: -J.attitude().roll * 2, yaw: 0, throttle: [0.75, 0.75], brakeL: 0, brakeR: 0 });
      __G.cockpitCam = true; window.__ov = null; return [x, z].map(v => +v.toFixed(0)); })()`);
    await h.eval(`(() => { window.__sawLaunch = false; const w = () => { window.__sawLaunch ||= __G.RWR.launch; requestAnimationFrame(w); }; w(); return 1; })()`);
    await h.waitFor(`__G.RWR.threats.some(t => t.kind === 'S' || t.kind === '2')`, 30000);
    await h.eval(ST); await h.shot('hornet-cockpit-search');
    await h.waitFor(`__s.def.lockT >= __s.def.T.lock`, 40000);
    await h.eval(ST); await h.shot('hornet-cockpit-lock');
    await h.expect(`__G.RWR.threats.some(t => t.kind === '2' && t.locked)`, 'RWR: SA-2 locked');
    // the battery at that moment, from the ground: the FAN SONG on the jet, the ready rails laid on the intercept
    await h.eval(`(() => { __G.cockpitCam = false; const s = __s, J = __G.JP.J, dx = J.pos.x - s.x, dz = J.pos.z - s.z, l = Math.hypot(dx, dz); window.__ov = { p: [s.x - dx / l * 40 + dz / l * 25, s.y + 10, s.z - dz / l * 40 - dx / l * 25], t: [s.x + dx / l * 30, s.y + 8, s.z + dz / l * 30] }; return 1; })()`); await h.wait(300); await h.shot('sa2-rails-laid'); await h.eval('(window.__ov = null, __G.cockpitCam = true, 1)');
    await h.waitFor(`__G.war.defence.missiles.some(m => m.player)`, 40000);
    await h.eval(`(window.__m = __G.war.defence.missiles.find(m => m.player), 1)`);
    await h.eval('(__G.cockpitCam = false, 1)'); await h.eval(`(() => { const m = __m; window.__ov = { p: [m.p.x + 30, Math.max(__G.terrainH(m.p.x + 30, m.p.z + 30), 0) + 6, m.p.z + 30], t: [m.p.x, m.p.y + 10, m.p.z] }; return 1; })()`); await h.wait(200); await h.shot('sa2-launch-ground');
    await h.eval(`(window.__ov = null, __G.cockpitCam = true, 1)`); await h.wait(1600); await h.eval(ST); await h.shot('hornet-cockpit-launch'); await h.eval('(__G.cockpitCam = false, 1)');
    await h.expect(`window.__sawLaunch`, 'RWR: launch (seen while the round flew)');
    // flares do nothing to a radar SAM; chaff gets a roll
    await h.key('tap', 'Insert'); await h.wait(200); await h.key('tap', 'Delete'); await h.wait(300); await h.key('tap', 'Delete');
    await h.eval(`(() => { __G.cockpitCam = false; const m = __m, J = __G.JP.J; window.__ovf = () => { const d = Math.hypot(J.pos.x - m.p.x, J.pos.z - m.p.z) || 1; return { p: [J.pos.x + (J.pos.x - m.p.x) / d * 25 + 6, J.pos.y + 6, J.pos.z + (J.pos.z - m.p.z) / d * 25], t: [m.p.x, m.p.y, m.p.z] }; }; return 1; })()`); await h.wait(300); await h.shot('hornet-view-incoming');
    await h.waitFor(`!__G.war.defence.missiles.includes(__m)`, 40000);
    await h.eval(`({ decoyed: __m.decoy ? (__G.war.defence.CM.flares.includes(__m.decoy) ? 'flare' : 'chaff') : 'none', hurt: __G.G.hp })`);
    await h.expect(`!__m.decoy || !__G.war.defence.CM.flares.includes(__m.decoy)`, 'SA-2 never decoyed by a flare');
    await h.eval(`(() => { window.__ovf = null; const J = __G.JP.J; window.__ov = { p: [J.pos.x + 60, J.pos.y + 20, J.pos.z + 60], t: [__m.p.x, __m.p.y, __m.p.z] }; return 1; })()`); await h.wait(300); await h.shot('sa2-burst');
    await h.eval('(window.__ov = null, __G.JP.autopilot = null, 1)');
  }
  if (!ONLY || ONLY === 'tomcat') {
    await h.goto(Q + '&auto&peace');
    await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 30000); await h.wait(1200);
    await h.key('tap', 'Digit8'); await h.wait(800);
    await h.expect('__G.G.craft === "tomcat"');
    await h.eval(OVERRIDE);
    await h.eval(`(() => { window.T = __G.tomcatC.TP; window.A = T.A; A.cat = null; const c = __G.war.carrier; A.reset(c.p.x + 400, 0, c.p.z - 1500, 0.3, { running: true, airborne: true, alt: 400, speed: 150 }); for (const e of A.eng) e.n = 0.9;
      T.autopilot = (A, dt) => ({ pitch: Math.max(-1, Math.min(1, -A.vel.y * 0.03 + (400 - A.pos.y) * 0.004)), roll: -A.attitude().roll * 2, yaw: 0, throttle: [0.8, 0.8], brakeL: 0, brakeR: 0 }); __G.cockpitCam = false; return 1; })()`);
    await h.wait(800);
    await h.eval('(window.__f0 = T.cm.flare, window.__c0 = T.cm.chaff, 1)');
    // a camera beside and below the jet that keeps the newest flare and the jet in view (flares: the cm.js list)
    await h.eval(`(() => { const f = new __G.THREE.Vector3(), FL = __G.war.defence.CM.flares; window.__ovf = () => { A.forward(f); const q = FL.length ? FL[FL.length - 1] : { x: A.pos.x + f.x * -20, y: A.pos.y - 8, z: A.pos.z + f.z * -20 }, cx = (q.x + A.pos.x) / 2, cy = (q.y + A.pos.y) / 2, cz = (q.z + A.pos.z) / 2; return { p: [q.x * 0.7 + cx * 0.3 + f.z * 32 - f.x * 6, q.y - 3, q.z * 0.7 + cz * 0.3 - f.x * 32 - f.z * 6], t: [q.x * 0.7 + cx * 0.3, q.y * 0.7 + cy * 0.3, q.z * 0.7 + cz * 0.3] }; }; return 1; })()`);
    await h.key('tap', 'Insert'); await h.wait(250); await h.key('tap', 'Insert');
    // freeze the game (G.state 'paused', no menu) the moment the flares burn, so slow headless frames don't lose them
    await h.waitFor(`__G.war.defence.CM.flares.length >= 2 && __G.war.defence.CM.flares.some(f => f.age > 0.6)`, 60000);
    await h.eval(`(__G.G.state = 'paused', 1)`); await h.wait(1500); await h.shot('tomcat-flares'); await h.eval(`(__G.G.state = 'play', 1)`);
    await h.waitFor(`__G.war.defence.CM.flares.some(f => f.age > 2.2)`, 60000); await h.eval(`(__G.G.state = 'paused', 1)`); await h.wait(1500); await h.shot('tomcat-flares-trails'); await h.eval(`(__G.G.state = 'play', 1)`);
    await h.key('tap', 'Delete'); await h.wait(500); await h.shot('tomcat-chaff');
    await h.eval(`({ f: T.cm.flare, c: T.cm.chaff, line: T.weapLine() })`);
    await h.expect('T.cm.flare === __f0 - 4 && T.cm.chaff === __c0 - 2', 'Tomcat ALE-39: two flare pairs, one chaff pair');
    // the RIO's counters
    await h.eval(`(window.__ov = null, window.__ovf = null, __G.cockpitCam = true, T.setSeat(1), __G.head.yaw = -1.2, __G.head.pitch = -0.75, 1)`); await h.wait(1500); await h.shot('tomcat-rio-cm-panel');
    await h.eval(`(__G.head.yaw = 0, __G.head.pitch = 0, T.setSeat(0), 1)`);
  }
  if (!ONLY || ONLY === 'sr71') {
    // 3. SR-71 at Mach 3.1 / 75,000 ft, 25 km from IRONHOLD: the battery's long-range shot leaves a real rail
    await h.goto(Q + '&auto&peace&fly=sr71air');
    await h.waitFor("window.__G && __G.G.state==='play' && __G.G.craft==='sr71'", 60000); await h.wait(1500);
    await h.eval(OVERRIDE);
    await h.eval(`(() => { window.S = __G.sr71C; window.P = S.P; window.A = P.A; window.ff = sec => { for (let t = 0; t < sec; t += 0.05) { P.update(0.05); if (!P.alive) break; } return { sams: P.sams.length, alt: Math.round(A.altFt) }; };
      let b = null; for (const I of __G.ISLANDS) for (const s of I.structs) if (s.sam && !s.dead) b = b || s; window.__b = b; if (!b) return null;
      S.placeInAir(b.x - 25000, 0, b.z, -Math.PI / 2, { ft: 75000, mach: 3.1, fuelLb: 40000, thr: 0.85 }); A.ap.on = true; A.ap.pitch = 'alt'; A.ap.alt = A.pos.y; A.ap.roll = 'hdg'; A.ap.hdg = A.heading; P.samSoon(); return [b.I.name, P.def]; })()`);
    await h.eval('ff(3)'); await h.expect('P.sams.length > 0 && !!P.sams[0].vis', 'the SR-71 SAM came off a rail with its visual');
    await h.eval(`(() => { const b = __b, m = P.sams[0]; window.__ov = { p: [b.x + 45, b.y + 6, b.z + 50], t: [m.p.x, m.p.y, m.p.z] }; return { rails: b.mesh.userData.launchers.map(L => L.state[0]).join(''), y: Math.round(m.p.y), ph: m.vis.phase }; })()`);
    await h.wait(600); await h.shot('sr71-sam-launch-ground');
    await h.eval('ff(9)'); await h.eval(`(() => { const m = P.sams[0]; if (!m) return 0; const d = m.v.clone().normalize(); window.__ov = { p: [m.p.x - d.x * 120 + 60, m.p.y - d.y * 120, m.p.z - d.z * 120 + 60], t: [m.p.x, m.p.y, m.p.z] }; return { ph: m.vis && m.vis.phase, y: Math.round(m.p.y) }; })()`);
    await h.wait(600); await h.shot('sr71-sam-climbing');
    await h.eval('(ff(90), { sams: P.sams.length, alive: P.alive, feed: [...document.querySelectorAll("#feed div")].slice(-3).map(d => d.textContent) })');
    await h.eval('(window.__ov = null, 1)');
  }
}
