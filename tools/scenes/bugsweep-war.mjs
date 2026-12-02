// (ngc/bugsweep-2) A WAR LEFT TO RUN: ?debug&auto, the AI war live for 3 x 20 s of game time with pictures, then 600 s of
// war time fast-forwarded in 120 s chunks (war.update + fx.update, as groundwar.mjs does), then 20 s live again. After
// every chunk: every war unit and ground-sim unit (type, side, position, hp, state), and the checks a player would call a
// bug: a ground unit standing in the sea, two units of a kind inside each other, NaN positions, an aircraft sitting on
// the ground away from any pad or deck, scene-graph growth, the crash log's E01-E05 / E08 lines, console errors.
//   CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/bugsweep-war.mjs --no-benchmark
export default async function (h) {
  await h.goto('?debug&auto&kb&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 160000);
  await h.eval(`(() => { const G = __G, W = G.war, T = G.terrainH;
    const SCN = (() => { let s = W.carrier.mesh; while (s.parent) s = s.parent; return s; })();   // the bridge has no scene field: the root above the carrier's mesh
    const count = () => { let n = 0; SCN.traverse(() => n++); return n; };
    window.__ff = (secs, dt = 1 / 30) => { for (let i = 0; i < secs / dt; i++) { W.update(dt, G.PL, false); G.fx.update(dt); } return W.time; };
    window.__snap = () => {
      const units = W.units.map((u, i) => ({ i, type: u.type, kind: u.kind, side: u.side, x: Math.round(u.p.x), y: +u.p.y.toFixed(1), z: Math.round(u.p.z), hp: u.hp == null ? null : Math.round(u.hp), state: u.state || (u.ai && u.ai.state) || (u.rot && u.rot.AI && u.rot.AI.phase) || null, landed: !!u.landed, dead: !!(u.dead || u.dying), ground: T(u.p.x, u.p.z) < 0 ? 'sea' : 'land' }));
      const GS = W.ground && W.ground.sim, gunits = GS ? GS.units.filter(u => u.alive).map(u => ({ id: u.id, kind: u.kind, side: u.side, x: Math.round(u.x), z: Math.round(u.z), y: u.y == null ? null : +u.y.toFixed(1), transit: !!u.transit, able: u.able, terrain: +T(u.x, u.z).toFixed(1) })) : [];
      const bad = [];
      for (const u of units) { if (!Number.isFinite(u.x) || !Number.isFinite(u.y) || !Number.isFinite(u.z)) bad.push({ what: 'NaN position', u }); }
      for (const u of gunits) { if (!u.transit && u.terrain < -0.3 && u.kind !== 'hovertank') bad.push({ what: 'ground unit in the sea', u }); if (!Number.isFinite(u.x) || !Number.isFinite(u.z)) bad.push({ what: 'NaN ground unit', u }); }
      for (let a = 0; a < units.length; a++) for (let b = a + 1; b < units.length; b++) { const A = units[a], B = units[b]; if (A.dead || B.dead || A.type !== B.type) continue; if (Math.hypot(A.x - B.x, A.z - B.z) < 1.5 && Math.abs(A.y - B.y) < 2) bad.push({ what: 'two units inside each other', a: A, b: B }); }
      for (let a = 0; a < gunits.length; a++) for (let b = a + 1; b < gunits.length; b++) { const A = gunits[a], B = gunits[b]; if (A.kind !== B.kind || A.transit || B.transit) continue; if (Math.hypot(A.x - B.x, A.z - B.z) < 0.4) bad.push({ what: 'two ground units inside each other', a: A, b: B }); }
      const air = units.filter(u => !u.dead && ['escort', 'transport', 'drone', 'shrike', 'reaper', 'shahed', 'bomber', 'rotary'].includes(u.type));
      for (const u of air) { const padNear = G.ISLANDS.some(I => I.pad && Math.hypot(I.pad.x - u.x, I.pad.z - u.z) < 60), deck = W.deckY(u.x, u.z) > -1e8; if (u.landed && !padNear && !deck) bad.push({ what: 'aircraft on the ground away from any pad or deck', u }); }
      const byType = {}; for (const u of units) { const k = u.side + ':' + (u.type || u.kind); byType[k] = (byType[k] || 0) + 1; }
      return { t: Math.round(W.time), n: units.length, byType, ground: { n: gunits.length, kinds: gunits.reduce((o, u) => (o[u.side + ':' + u.kind] = (o[u.side + ':' + u.kind] || 0) + 1, o), {}) }, scene: count(), heli: { alive: G.Z.alive, landed: G.H.landed, pos: G.H.pos.toArray().map(v => Math.round(v)) }, islands: G.ISLANDS.map(I => I.name + ':' + I.owner).join(' '), mat: G.G.mat, lives: G.G.lives, bad, units: units.filter(u => !u.dead), gunits };
    };
    window.__crash = () => String(localStorage.getItem('tz_crashlog') || '').split('\\n').filter(l => /E0[1-5]|E08|E09/.test(l)).slice(-40);
    const K = W.units.find(u => u.type === 'carrier' && u.side === 2), S = G.ISLANDS.find(I => I.name === 'SANDBAR');
    return { kraken: K ? [Math.round(K.p.x), Math.round(K.p.z)] : null, sandbar: S ? [Math.round(S.pad.x), Math.round(S.pad.z)] : null, krakenToSandbar: K && S ? Math.round(Math.hypot(K.p.x - S.pad.x, K.p.z - S.pad.z)) : null, scene: count() }; })()`, 'the war at the start (KRAKEN to SANDBAR: the hover tank crosses at 15 m/s)');
  await h.eval('__snap()', 'snapshot 0');
  await h.shot('war-start');
  for (let k = 1; k <= 3; k++) { await h.wait(20000); await h.eval('__snap()', `live snapshot ${k} (+20 s game time)`); await h.key('tap', 'KeyC'); await h.wait(300); await h.shot(`war-live-${k}`); await h.key('tap', 'KeyC'); }
  for (let k = 1; k <= 5; k++) { await h.eval('__ff(120)', `fast-forward chunk ${k}: 120 s of war`); await h.eval('__snap()', `snapshot after fast-forward ${k}`); await h.eval('__crash()', 'crash log E-lines so far'); }
  await h.wait(20000); await h.eval('__snap()', 'live snapshot after the fast-forwards (+20 s game time)');
  await h.key('tap', 'KeyC'); await h.wait(300); await h.shot('war-after-ff-chase'); await h.key('tap', 'KeyC');
  await h.key('tap', 'KeyM'); await h.wait(600); await h.shot('war-map'); await h.key('tap', 'KeyM');
  await h.eval("({ feed: document.getElementById('feed').textContent.slice(0, 600), war: document.getElementById('war').textContent, msg: document.getElementById('msg').textContent })", 'the HUD at the end');
  await h.eval('__crash()', 'crash log E-lines (the whole ring)');
  // (ngc/bugsweep-2) the machines holding each island the enemy holds: how they stand round its pad (the gate's run had
  // every STRIDER of a captured island inside the others on its pad), then a picture of the biggest group from the air
  await h.eval(`(() => { const GS = __G.war.ground.sim, out = []; let best = null;
    for (const I of __G.ISLANDS) { if (I.owner !== 2 || !I.pad) continue; const us = GS.units.filter(u => u.alive && u.kind === 'strider' && u.B && u.B.I === I); if (!us.length) continue;
      let mn = 1e9; for (let a = 0; a < us.length; a++) for (let b = a + 1; b < us.length; b++) mn = Math.min(mn, Math.hypot(us[a].x - us[b].x, us[a].z - us[b].z));
      const row = { island: I.name, striders: us.length, minPair: us.length > 1 ? +mn.toFixed(2) : null, toPad: us.map(u => +Math.hypot(u.x - I.pad.x, u.z - I.pad.z).toFixed(1)), states: [...new Set(us.map(u => u.ai && u.ai.state))] };
      out.push(row); if (!best || us.length > best.n) best = { n: us.length, I }; }
    window.__grp = best && best.I; return out; })()`, 'the STRIDERs on each enemy-held island: pairwise minimum and distance to the pad');
  // (the war draws a STRIDER only near its ear (the camera: main.js sets the ear from zCam before war.update) and only where
  // our side can see (fog of war): the first run's picture moved the render camera alone, so the war still heard and drew
  // from the carrier 3 km away and the machines were not drawn. Now the ear is moved too (before each war update) and the
  // fog is lifted - what a player in a Huey overhead would see, his aircraft being a vision source)
  await h.eval(`(() => { const G = __G, W = G.war, T = G.THREE, r = G.renderer, cam = new T.PerspectiveCamera(55, 1, 0.3, 2500), orig = r.render.bind(r), I = window.__grp; if (!I) return null;
    const y = Math.max(G.terrainH(I.pad.x, I.pad.z), 0); cam.position.set(I.pad.x + 30, y + 26, I.pad.z + 30); cam.up.set(0, 1, 0); cam.lookAt(I.pad.x, y + 1, I.pad.z);
    G.fog.enabled = false; const up = W.update.bind(W); W.update = (...a) => { G.zCam.position.copy(cam.position); return up(...a); };
    r.render = (s, c) => { if (c !== G.zCam) return orig(s, c); cam.aspect = c.aspect; cam.updateProjectionMatrix(); G.zCam.position.copy(cam.position); return orig(s, cam); };
    return I.name; })()`, 'camera (and the war ear) over the biggest group, fog of war lifted');
  await h.waitFor(`(() => { const GS = __G.war.ground.sim, V = __G.war.ground.views; return GS.units.filter(u => u.alive && u.kind === 'strider' && u.B && u.B.I === __grp).every(u => !u.lite && V.get(u.id) && V.get(u.id).group.visible); })()`, 120000);
  await h.wait(3000);
  await h.eval(`(() => { const GS = __G.war.ground.sim, V = __G.war.ground.views, us = GS.units.filter(u => u.alive && u.kind === 'strider' && u.B && u.B.I === __grp); let mn = 1e9; for (let a = 0; a < us.length; a++) for (let b = a + 1; b < us.length; b++) mn = Math.min(mn, Math.hypot(us[a].x - us[b].x, us[a].z - us[b].z)); return { n: us.length, drawn: us.filter(u => V.get(u.id) && V.get(u.id).group.visible).length, full: us.filter(u => !u.lite).length, minPair: +mn.toFixed(2), states: [...new Set(us.map(u => u.ai && u.ai.state))] }; })()`, 'the group under the camera: drawn, on the full walker sims, pairwise minimum');
  await h.shot('enemy-pad-from-the-air');
  await h.expect('__snap().bad.length === 0', 'no unit in the sea, inside another, NaN or stranded');
  await h.expect('__G.Z.alive || __G.G.lives > 0', 'the game is still playable');
}
