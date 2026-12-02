// QA (ngc/qa-sweep): the third-person camera inside the ALBATROSS - every island room, the hangar, the island's outside
// from the deck. Regression scene for GR.clearView (the interior walls) and GR.floor's big-step answer inside the
// interior zones (the camera clamp no longer lifts the camera onto the island top deck / the flight deck).
// Each spot: the Marine placed first person, V to third person, a shot, then the CAMERA CHECK: the rendering camera in
// the ship frame against the Marine's feet (dy: the camera stays on his level, 0.25 .. 3.15 m over his feet indoors:
// every level is 3.2 m or more) and against the interior walls (inBox: the camera inside no wall box); Y (get in)
// reaches no craft on another deck.
//   from tools/:  CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/qa_third.mjs --no-benchmark
import { install } from '../qa-tourkit.mjs';
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.6&sea=2');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 60000);
  await install(h);
  await h.eval(`(() => { const c = __G.war.carrier; c.path = []; c.goal = null; c.speed = 0; c.v.set(0, 0, 0);
    __Q.at = (lx, y, lz, yawRel, pitch = 0) => { const c = __G.war.carrier, w = __G.GR.toWorld(c, lx, lz); const ok = __G.foot.spawnAt({ x: w.x, y: c.p.y + y, z: w.z, yaw: c.yaw + yawRel }); __G.marine.aim(c.yaw + yawRel, pitch); return ok; };
    __Q.tw = (tx, y, tz, yawRel, pitch = 0) => __Q.at(10.5 + tx, y, 6 + tz, yawRel, pitch);
    // the camera check: the rendering camera and the Marine's feet in the ship frame; inside a wall box?
    __Q.camCheck = () => { const G = __G, c = G.war.carrier, cam = window.__rc, p = cam.getWorldPosition(new G.THREE.Vector3()), s = G.GR.toShip(c, p.x, p.y, p.z), F = G.foot.W, f = G.GR.toShip(c, F.x, F.y, F.z);
      const r = v => +v.toFixed(2), B = c.interior.boxes().find(b => s.x > b[0] && s.x < b[1] && s.z > b[2] && s.z < b[3] && s.y > b[4] && s.y < b[5]);
      return { feet: [r(f.x), r(f.y), r(f.z)], cam: [r(s.x), r(s.y), r(s.z)], dy: r(s.y - f.y), d: r(Math.hypot(s.x - f.x, s.z - f.z)), inBox: B ? B.map(r) : null, persp: !!cam.isPerspectiveCamera, view: G.marine.view }; };
    // the exterior model inside a room: the nearest 'albatross-hull' hit of five rays from the rendering camera (centre,
    // up, down, left, right), past the near plane; indoors a hull face within 2.5 m is the model crossing the room.
    // A level face 2.2 m or more over the Marine's feet (the room's ceiling: the next level's box) or at / under his feet
    // (its floor) is the room's own and is not counted.
    // (2026-11-10) A hull face behind the interior's own walls, furniture or door leaves (the visible meshes of the
    // 'albatross-interior' group, the scene's door-leaf instanced meshes) is not seen and is not counted either: the
    // bridge-port spot's 2.32 m face was the port bridge wing's top, outside the shut wing door, behind the bridge's wall.
    __Q.hullRay = (full) => { const T = __G.THREE, cam = window.__rc, sc = window.__sc, c = __G.war.carrier, F = __G.foot.W, fy = __G.GR.toShip(c, F.x, F.y, F.z).y, hull = [], occ = []; cam.updateMatrixWorld(); sc.traverse(o => { if (o.isMesh && o.name === 'albatross-hull') hull.push(o); });
      sc.traverseVisible(o => { if (o.name === 'albatross-interior') o.traverseVisible(m => { if (m.isMesh) occ.push(m); }); });
      for (const o of sc.children) if (o.isInstancedMesh && o.visible && o.renderOrder === -3 && o.count > 0) occ.push(o);
      let best = 99, at = null, hidden = null; for (const [nx, ny] of [[0, 0], [0, 0.5], [0, -0.5], [-0.6, 0], [0.6, 0]]) { const rc = new T.Raycaster(); rc.setFromCamera(new T.Vector2(nx, ny), cam); const hits = [], ohits = []; for (const o of hull) o.raycast(rc, hits);
        for (const o of occ) { try { o.raycast(rc, ohits); } catch (e) { /* skip */ } } let od = 99, on = null; for (const x of ohits) if (x.distance > cam.near && x.distance < od) { od = x.distance; on = x.object.name || x.object.type; }
        for (const x of hits) { if (x.distance <= cam.near || x.distance >= best) continue; const sp = __G.GR.toShip(c, x.point.x, x.point.y, x.point.z), sy = sp.y, n = x.face.normal.clone().transformDirection(x.object.matrixWorld);
          if (Math.abs(n.y) > 0.9 && (sy - fy > 2.2 || sy - fy < 0.05)) continue;
          if (od < x.distance) { if (!hidden || x.distance < hidden.d) hidden = { d: +x.distance.toFixed(2), y: +(sy - fy).toFixed(2), ny: +n.y.toFixed(2), ray: [nx, ny], tower: [+(sp.x - 10.5).toFixed(2), +(sy - 8).toFixed(2), +(sp.z - 6).toFixed(2)], behind: on, at: +od.toFixed(2) }; continue; }
          best = x.distance; at = { y: +(sy - fy).toFixed(2), ny: +n.y.toFixed(2), ray: [nx, ny] }; } }
      return full ? { d: +best.toFixed(2), at, hidden } : +best.toFixed(2); };
    // a stairwell's shaft: a vertical ray (ship frame x, z) from y0 to y1 against the island model; any hit is a face of the
    // model across the stairwell (the stacked level boxes' tops and bottoms close the hole the interior leaves for the stairs)
    __Q.well = (x, z, y0, y1) => { const T = __G.THREE, c = __G.war.carrier, hull = []; window.__sc.traverse(o => { if (o.isMesh && o.name === 'albatross-hull') hull.push(o); });
      // up from y0 (faces looking down: a ceiling over the well) and down from y1 (faces looking up: a floor across it)
      const w0 = __G.GR.toWorld(c, x, z), out = [], hits = [];
      for (const [y, d, k] of [[y0, 1, 1], [y1, -1, -1]]) { hits.length = 0; const rc = new T.Raycaster(new T.Vector3(w0.x, c.p.y + y, w0.z), new T.Vector3(0, d, 0), 0, y1 - y0); for (const o of hull) o.raycast(rc, hits); for (const h of hits) out.push(+(y + k * h.distance).toFixed(2)); }
      return out; };
    // what the rendering camera sees first through screen point (nx, ny) among the carrier's visible meshes: name chain,
    // distance, ship-frame y of the point and the face normal's y (logged at every indoor spot)
    __Q.firstHit = (nx = 0, ny = 0) => { const T = __G.THREE, cam = window.__rc, c = __G.war.carrier, ms = []; cam.updateMatrixWorld(); c.mesh.traverseVisible(o => { if (o.isMesh) ms.push(o); });
      const rc = new T.Raycaster(); rc.setFromCamera(new T.Vector2(nx, ny), cam); const hits = []; for (const o of ms) { try { o.raycast(rc, hits); } catch (e) { /* skip */ } }
      const x = hits.filter(x => x.distance > cam.near).sort((a, b) => a.distance - b.distance)[0]; if (!x) return null; const chain = []; for (let q = x.object; q && chain.length < 4; q = q.parent) chain.push(q.name || q.type);
      const s = __G.GR.toShip(c, x.point.x, x.point.y, x.point.z), n = x.face ? x.face.normal.clone().transformDirection(x.object.matrixWorld) : null;
      return { chain: chain.join('<'), d: +x.distance.toFixed(2), y: +s.y.toFixed(2), ny: n ? +n.y.toFixed(2) : null }; };
    __Q.hull = (v) => { window.__sc.traverse(o => { if (o.name === 'albatross-hull') o.visible = v; }); return 1; };
    return 1; })()`);
  if (await h.eval("__G.G.craft !== 'foot'")) { await h.key('tap', 'KeyY'); await h.waitFor("__G.G.craft === 'foot'", 10000); }
  await h.eval('(() => { for (const k of ["port", "trunk", "hatch", "prifly"]) { const D = __DOORS.get("ALBATROSS#" + k); if (D) __DOORS.open(D); } return 1; })()');
  // [name, frame ('tw' tower / 'at' ship), x, y, z, yawRel, pitch, indoor]
  const spots = [
    ['fdc-board', 'tw', -1.2, 8, -1.0, -1.57, -0.3, 1], ['ready-room', 'tw', 0.5, 11.2, -1.0, 0, -0.1, 1], ['ready-room-looking-down', 'tw', 0.5, 11.2, -1.0, 0, -0.7, 1],
    ['ready-room-looking-up', 'tw', 0.5, 11.2, -3.0, 3.14, 0.45, 1], ['flag-plot', 'tw', 1.6, 14.4, 2.0, 0.6, -0.2, 1], ['flag-plot-fwd', 'tw', 0.0, 14.4, -5.5, 3.14, -0.1, 1],
    ['bridge', 'tw', 0.2, 17.1, 1.0, 0, -0.08, 1], ['bridge-port', 'tw', -1.6, 17.1, -1.0, 0.5, -0.05, 1], ['prifly-status-board', 'tw', -1.0, 21.3, 1.2, 3.14, -0.1, 1],
    ['bridge-wing-port', 'tw', -3.2, 17.15, -3.2, 1.57, -0.1, 0], ['top-deck', 'tw', 0.8, 21.35, -4.5, 3.14, -0.2, 0], ['catwalk-o7', 'tw', -3.0, 14.45, 2.0, 0, -0.1, 0],
    ['deck-back-to-the-island', 'tw', -3.4, 8, -1.0, 1.57, -0.1, 0],
    ['hangar-mid', 'at', 2, 4.25, 0, 0, -0.05, 1], ['hangar-lift1', 'at', 9, 4.25, -17, -1.57, 0, 1], ['hangar-aft', 'at', -3, 4.25, 44, 0, -0.05, 1], ['hangar-looking-down', 'at', 2, 4.25, 0, 0, -0.7, 1],
  ];
  const only = process.env.QA_SPOTS ? process.env.QA_SPOTS.split(',') : null;
  for (const [n, fr, x, y, z, yr, p, indoor] of spots) {
    if (only && !only.includes(n)) continue;
    await h.eval(`(__G.marine.view = 'first', __Q.${fr}(${x}, ${y}, ${z}, ${yr}, ${p}))`);
    await h.wait(900);
    // Y (get in) offers only a craft on the Marine's own deck: the deck jeep on PARK 1 stands right over hangar-lift1
    const door = `(() => { const W = __G.foot.W, d = __G.crafts.nearestDoor(W.x, W.y + 1, W.z, 2.6); if (!d) return null; const f = d.def.frame({ x: 0, y: 0, z: 0, yaw: 0 }); return { id: d.def.id, seat: d.seat, dy: +(f.y - W.y).toFixed(2) }; })()`;
    const dr = await h.eval(door, n + ': the door in reach (Y)');
    if (dr) await h.expect(`(() => { const r = ${door}; return !r || Math.abs(r.dy) < 2.5; })()`, `${n}: Y does not reach a craft on another deck (${dr.id} ${dr.dy} m)`);
    await h.eval("(__G.marine.view = 'third', 1)"); await h.wait(1200); await h.shot('third-' + n);
    // the spot that had a hull face 2.33 m ahead: the same view with the island model hidden (identical = not seen)
    if (n === 'bridge') { await h.eval('(__G.war.carrier.parts.band.visible = false, 1)'); await h.wait(500); await h.shot('third-' + n + '-band-hidden'); await h.eval('(__G.war.carrier.parts.band.visible = true, 1)'); await h.wait(300); }
    if (n === 'bridge-port') { await h.eval('__Q.hull(false)'); await h.wait(500); await h.shot('third-' + n + '-model-hidden'); await h.eval('__Q.hull(true)'); await h.wait(300); }
    const c = await h.eval('__Q.camCheck()', n + ': camera check (ship frame)');
    if (indoor) await h.eval('({ centre: __Q.firstHit(0, 0), low: __Q.firstHit(0, -0.4) })', n + ': first visible carrier mesh through the centre and low in the frame');
    await h.eval('({ shots: __G.marine.R.shots, live: __G.marine.R.projectiles.length, tracers: __G.marine.R.projectiles.filter(P => P.tracer).length })', n + ': the Marine\'s rounds (thin red lines in the shots)');
    await h.expect(`(() => { const c = __Q.camCheck(); return c.view === 'third' && c.persp && !c.inBox; })()`, `${n}: the third-person camera inside no wall`);
    if (indoor) await h.expect('__Q.hullRay() > 2.5', `${n}: no face of the island model within 2.5 m in front of the camera (was ${JSON.stringify(await h.eval('__Q.hullRay(true)'))})`);
    if (indoor) await h.expect(`(() => { const c = __Q.camCheck(); return c.dy > 0.25 && c.dy < 3.15; })()`, `${n}: the third-person camera stays on the Marine's level (0.25 .. 3.15 m over his feet, under the next deck; was ${c && c.dy})`);
    await h.eval("(__G.marine.view = 'first', 1)");
  }
  // first person below and above the window bands (the flag plot's 1.18-1.93 m, Pri-Fly's 0.8-2.2 m over the floor):
  // crouched and prone in the flag plot and Pri-Fly, half way up the stairs to the bridge looking back down
  for (const [n, x, y, z, yr, p, st] of [['fp-flag-plot-crouch', 1.0, 14.4, -1.0, 3.14, -0.1, 'crouch'], ['fp-flag-plot-prone', 0.5, 14.4, 2.8, 0, 0.05, 'prone'], ['fp-prifly-prone', -1.0, 21.3, 2.0, 1.57, 0.05, 'prone'], ['fp-bridge-stairs-looking-down', -1.85, 16.4, 0.2, 0, -0.45, 'stand']]) {
    if (only && !only.includes(n)) continue;
    await h.eval(`(__G.marine.view = 'first', __Q.tw(${x}, ${y}, ${z}, ${yr}, ${p}))`); await h.wait(600);
    if (st !== 'stand') { await h.eval(`__G.marine.input({ stance: '${st}' })`); await h.wait(3000); }
    await h.eval(`(__G.marine.aim(__G.war.carrier.yaw + ${yr}, ${p}), 1)`); await h.wait(900); await h.shot(n);
    await h.eval(`({ stance: __G.marine.S.stance, eye: (() => { const c = __G.war.carrier, e = __G.marine.S.eye, s = __G.GR.toShip(c, e.x, e.y, e.z); return [+s.x.toFixed(2), +s.y.toFixed(2), +s.z.toFixed(2)]; })(), hull: __Q.hullRay(true) })`, n + ': eye (ship frame), nearest island-model face ahead');
    if (st !== 'stand') await h.expect(`__G.marine.S.stance === '${st}'`, `${n}: the Marine is ${st}`);
    await h.expect('__Q.hullRay() > 2.5', `${n}: no face of the island model within 2.5 m in front of the eye`);
    if (st !== 'stand') { await h.eval("__G.marine.input({ stance: 'stand' })"); await h.wait(2500); }
  }
  // the three inclined ladders up the island (shipint.js stair(): O-3 -> O-5, O-5 -> O-7, O-7 -> the bridge): the shaft
  // clear of the island model's faces, and first person at the foot looking up and at the head looking down, each shot a
  // second time with the island model hidden (what is left is the interior: a difference is the model in the well)
  for (const [n, wx, wz, y0, y1, foot, head] of [
    ['well-o3-o5', -0.55, 3.0, 8.3, 11.6, [-0.55, 8, 0.4, 3.14, 0.5], [-0.55, 11.2, 6.4, 0, -0.6]],
    ['well-o5-o7', 1.75, 3.5, 11.6, 14.8, [1.75, 11.2, 6.2, 0, 0.5], [1.75, 14.4, 0.4, 3.14, -0.6]],
    ['well-o7-bridge', -1.85, -0.6, 14.8, 17.5, [-1.85, 14.4, -3.2, 3.14, 0.45], [-1.85, 17.1, 1.9, 0, -0.6]]]) {
    if (only && !only.includes(n)) continue;
    const hits = await h.eval(`__Q.well(${10.5 + wx}, ${6 + wz}, ${y0}, ${y1})`, `${n}: island-model faces across the shaft (ship-frame y)`);
    await h.expect(`__Q.well(${10.5 + wx}, ${6 + wz}, ${y0}, ${y1}).length === 0`, `${n}: no face of the island model across the stairwell (${JSON.stringify(hits)})`);
    for (const [k, [x, y, z, yr, p]] of [['foot-looking-up', foot], ['head-looking-down', head]]) {
      await h.eval(`(__G.marine.view = 'first', __Q.tw(${x}, ${y}, ${z}, ${yr}, ${p}))`); await h.wait(900);
      await h.eval(`(__G.marine.aim(__G.war.carrier.yaw + ${yr}, ${p}), 1)`); await h.wait(900); await h.shot(`fp-${n}-${k}`);
      await h.eval('__Q.hull(false)'); await h.wait(500); await h.shot(`fp-${n}-${k}-model-hidden`); await h.eval('__Q.hull(true)');
    }
  }
  // the thin red line across the bridge-wing view (over the Marine's helmet, so drawn without the depth test or in a
  // later pass; 0 rounds fired): every visible line in the scenes the renderer drew this frame, then the shot again
  // with all of them hidden
  if (only && only.includes('lines-probe')) {
    await h.eval(`(__G.marine.view = 'first', __Q.tw(-3.2, 17.15, -3.2, 1.57, -0.1))`); await h.wait(900); await h.eval("(__G.marine.view = 'third', 1)"); await h.wait(1200); await h.shot('lines-probe-third-bridge-wing-port');
    await h.eval(`(() => { const r = __G.renderer, o = r.render.bind(r), seen = new Set(); window.__scenes = seen; r.render = (sc, cam) => { seen.add(sc); return o(sc, cam); }; setTimeout(() => { r.render = o; }, 3000); return 1; })()`); await h.wait(2500);
    await h.eval(`(() => { const out = []; let si = 0; for (const sc of window.__scenes) { si++; sc.traverseVisible(o => { if (!(o.isLine || o.isLineSegments || o.isPoints)) return; const m = o.material, chain = []; for (let q = o; q && chain.length < 4; q = q.parent) chain.push(q.name || q.type);
      const g = o.geometry, dr = g.drawRange ? g.drawRange.count : 0; out.push({ scene: si, kids: sc.children.length, chain: chain.join('<'), color: m.color && m.color.getHexString(), depthTest: m.depthTest, blend: m.blending, order: o.renderOrder, draw: dr === Infinity ? (g.attributes.position && g.attributes.position.count) : dr }); }); } return out; })()`, 'visible lines in every scene drawn');
    await h.eval(`(() => { window.__hiddenLines = []; for (const sc of window.__scenes) sc.traverseVisible(o => { if (o.isLine || o.isLineSegments) { o.visible = false; window.__hiddenLines.push(o); } }); return window.__hiddenLines.length; })()`, 'lines hidden'); await h.wait(1200);
    await h.shot('lines-probe-third-bridge-wing-port-lines-hidden');
    await h.eval('(window.__hiddenLines.forEach(o => (o.visible = true)), 1)');
  }
  // the island's port door (shipint door('port') at the tower frame's x -2.3, z -1.0): open from the deck, open and shut
  // from inside the FDC (the model's painted door used to stand in the opening; the leaf was 0.98 of it)
  if (!only || only.includes('port-door')) {
    const set = o => h.eval(`(() => { const D = __DOORS.get('ALBATROSS#port'); if (D) __DOORS.set(D, ${o}); return !!D; })()`);
    for (const [n, o, x, yr] of [['port-door-open-from-the-deck', true, -4.6, -1.57], ['port-door-open-from-inside', true, -0.4, 1.57], ['port-door-shut-from-inside', false, -0.4, 1.57], ['port-door-shut-from-the-deck', false, -4.6, -1.57]]) {
      await set(o); await h.eval(`(__G.marine.view = 'first', __Q.tw(${x}, 8, -1.0, ${yr}, 0))`); await h.wait(1200); await h.shot('fp-' + n);
    }
    await set(true);
  }
  // a jeep taken down a lift (U at the lift's console, main.js liftConsole): the vehicle chase camera in the hangar stays
  // under the flight deck (y 7.45 is the hangar's deckhead in the ship frame)
  if (!only || only.includes('hangar-jeep')) {
    await h.eval('(__G.war.carrier.parts.lift(0, "down"), 1)');
    await h.waitFor('__G.war.carrier.parts.lifts[0].y < 4.3', 300000);
    const ok = await h.eval(`(() => { const c = __G.war.carrier, V = __G.pool.list.find(V => V.type === 'm151' && V.exists && V.sim && __G.war.shipAt(V.sim.pos[0], V.sim.pos[2]) === c); if (!V) return 0;
      const w = __G.GR.toWorld(c, 3, 2); V.spawnAt({ x: w.x, y: c.p.y + 4.25 + 0.2, z: w.z, yaw: c.yaw + Math.PI, plat: c }, { running: true }); window.__J = V; return __G.crafts.control(V.id, 0, 'swap'); })()`, 'the deck M151 in the hangar');
    if (ok) {
      await h.eval('(__J.view = "chase", 1)'); await h.wait(2500); await h.shot('third-hangar-jeep-chase');
      const cc = await h.eval(`(() => { const G = __G, c = G.war.carrier, p = window.__rc.getWorldPosition(new G.THREE.Vector3()), s = G.GR.toShip(c, p.x, p.y, p.z), v = G.GR.toShip(c, __J.sim.pos[0], __J.sim.pos[1], __J.sim.pos[2]); return { jeep: [v.x, v.y, v.z].map(n => +n.toFixed(2)), cam: [s.x, s.y, s.z].map(n => +n.toFixed(2)) }; })()`, 'hangar jeep: chase camera (ship frame)');
      await h.expect(`(() => { const G = __G, c = G.war.carrier, p = window.__rc.getWorldPosition(new G.THREE.Vector3()), s = G.GR.toShip(c, p.x, p.y, p.z); return s.y > 4.5 && s.y < 7.45; })()`, `hangar jeep: the chase camera under the hangar deckhead (was ${cc && cc.cam[1]})`);
      await h.eval('(__J.view = "first", 1)');
    }
    await h.eval('(__G.war.carrier.parts.lift(0, "up"), 1)');
  }
}
