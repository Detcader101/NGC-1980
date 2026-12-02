// QA TOUR A (ngc/qa-sweep): the ship side of the clipping / placement sweep - every view a player can reach on and
// round the ALBATROSS, photographed at 1280x720 with close-ups: the deck and its parked aircraft and vehicles, the
// island, the hangar, every interior room (first and third person), the UH-1H (pilot, copilot, cabin with the troops
// seated, door gunner, crew chief, chase), the F-14 (pilot, RIO, chase, on the cat, the trap), the F/A-18 (cockpit,
// exterior), the CH-46 (cockpit, cabin with the squad seated, exterior), the enemy fleet (KRAKEN, LEVIATHAN, a
// freighter), an LCM-8 with an M113 aboard, the pause menu and the title screen.
// Every first-person spot runs qa_ship.mjs's FRONT CHECK (no person within 0.8 m of the eye); every parked craft gets
// the clearance probe (its lowest mesh point against the floor under it: floating / sunk in).
//   from tools/:  CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/qa_tour_a.mjs --no-benchmark
//   QA_PART=deck,island,hangar,tomcat,hornet,ch46,huey,fleet,menu,title   (any subset, in this order; kraken = the
//   fleet part's KRAKEN shots and deck probe only)
import { install, fp, cam, camObj, off, look, unhold, gap, parts, from } from '../qa-tourkit.mjs';
const SHIP = '__G.war.carrier';
export default async function (h) {
  const P = parts('deck,island,hangar,tomcat,hornet,ch46,huey,fleet,menu,title');
  await h.goto('?debug&auto&kb&peace&res=0.6&sea=2');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 60000);
  await install(h);
  await h.eval(`(() => { const c = __G.war.carrier; c.path = []; c.goal = null; c.speed = 0; c.v.set(0, 0, 0);
    // the Marine on the ship: ship frame (lx, y above the waterline, lz), facing yawRel (0 the bow, PI aft, -PI/2 starboard); tw: the tower frame
    __Q.at = (lx, y, lz, yawRel, pitch = 0) => { const c = __G.war.carrier, w = __G.GR.toWorld(c, lx, lz); const ok = __G.foot.spawnAt({ x: w.x, y: c.p.y + y, z: w.z, yaw: c.yaw + yawRel }); __G.marine.aim(c.yaw + yawRel, pitch); return ok; };
    __Q.tw = (tx, y, tz, yawRel, pitch = 0) => __Q.at(10.5 + tx, y, 6 + tz, yawRel, pitch);
    __Q.look = (yawRel, pitch = 0) => (__G.marine.aim(__G.war.carrier.yaw + yawRel, pitch), 1);
    __Q.loc = () => { const c = __G.war.carrier, F = __G.foot.W, s = __G.GR.toShip(c, F.x, F.y, F.z); return [+s.x.toFixed(2), +s.y.toFixed(2), +s.z.toFixed(2)]; };
    return 1; })()`);
  const onFoot = async () => { if (await h.eval("__G.G.craft !== 'foot'")) { await h.key('tap', 'KeyY'); await h.waitFor("__G.G.craft === 'foot'", 10000); } await h.eval("(__G.marine.view = 'first', 1)"); };
  const toHeli = async () => { await h.eval('(__G.toHeli(), 1)'); await h.waitFor("__G.G.craft === 'heli' && __G.H.landed", 20000); await h.wait(600); };
  const third = async (name) => { await h.eval("(__G.marine.view = 'third', 1)"); await h.wait(900); await h.shot(name); await h.eval("(__G.marine.view = 'first', 1)"); };
  const HUEY = '__Q.find(/^huey$/, { x: __G.H.pos.x, z: __G.H.pos.z })';   // the player's airframe (hueymodel.js group "huey"; the hangar's reserve airframes carry the same name)
  const HOVER = (xExpr, zExpr, agl, yaw) => `(() => { const G = __G, x = ${xExpr}, z = ${zExpr}, y = Math.max(G.groundY(x, z), 0) + ${agl}; G.H.reset(new G.THREE.Vector3(x, y, z), ${yaw}, false, 1); G.HI.setCollective(0.45);
    clearInterval(window.__hold); const ty = y; window.__hold = setInterval(() => { const H = G.H; if (!H.pos) return; const err = ty - H.pos.y; G.HI.setCollective(Math.max(0.2, Math.min(0.7, 0.45 + err * 0.02 - H.vel.y * 0.04))); }, 50); return Math.round(y); })()`;

  // ================================================================== the deck: scripted cameras, the parked craft close up, first person spots
  if (P('deck')) {
    for (const [n, p, t] of [
      ['deck-bow-low', [0, 10, -70], [0, 9, 0]], ['deck-stern-low', [-2.5, 10.5, 66], [-2.5, 9, 0]], ['deck-wires', [-14, 10.2, 46], [-2, 8, 34]], ['deck-wires-close', [-6, 8.8, 40], [-2, 8.05, 34]],
      ['deck-cat-1', [-6, 10, -2], [-2.5, 8.5, -40]], ['deck-parked-hornets', [2, 10.5, -42], [10, 9.5, -36]], ['deck-parked-tomcats', [1, 10.5, 20], [10, 9, 34]],
      ['deck-island-street', [4.5, 9.7, -16], [8, 10, 10]], ['deck-island-base', [3, 9.8, 6], [8.2, 10, 2]], ['deck-island-base-close', [2, 9.2, -9], [8.5, 10.5, 0]], ['deck-island-high', [-6, 28, -14], [10.5, 22, 4]],
      ['deck-ladders', [-0.5, 10.5, -4], [8.1, 12, -1.5]], ['deck-ladders-close', [3.5, 10.5, -2.5], [8.1, 12.5, -0.5]], ['deck-mast', [-4, 24, -10], [10.6, 28, 5]], ['deck-funnel', [-2, 25, 18], [10.5, 22, 12]], ['deck-catwalk-close', [-2, 15, 4], [7.6, 14.6, -1]],
      ['deck-vehicle-park', [-4, 10, -6], [-10.5, 8.5, -30]], ['deck-lso', [-10, 10, 34], [-15.5, 8.4, 43]], ['deck-lso-close', [-13, 9.2, 40], [-15.5, 8.6, 43]], ['deck-fantail', [8, 11, 64], [-4, 8, 50]],
      ['deck-overhead', [0, 90, 0], [0, 8, -1]], ['deck-crew-at-work', [2, 9.8, -48], [7, 8.8, -41]], ['deck-crew-close', [4, 9.4, -45], [7, 8.9, -41]],
      ['deck-lift1', [6, 11, -26], [18, 8, -17]], ['deck-bow-walk', [-1, 11, -38], [-4, 8.5, -52]], ['deck-jbd-close', [-6, 9.3, -22], [-2.5, 8.2, -28]], ['deck-edge-nets-close', [10, 9.2, -10], [14, 8.3, -14]],
    ]) await cam(h, n, SHIP, p, t);
    // the parked aircraft (albatross.js: instanced, the Hornet on lift 1, the Tomcat on the aft lift): where the instances are
    for (const [tag, mesh] of [['hornet', 'parked-hornets'], ['tomcat', 'parked-tomcats']]) {
      const at = await h.eval(`(() => { let m = null; __G.war.carrier.mesh.traverse(o => { if (o.name === '${mesh}') m = o; }); if (!m || !m.count) return null; const M = new __G.THREE.Matrix4().fromArray(m.instanceMatrix.array, 0), p = new __G.THREE.Vector3().setFromMatrixPosition(M); return [+p.x.toFixed(2), +p.y.toFixed(2), +p.z.toFixed(2), m.count]; })()`, `parked ${tag} (ship frame)`);
      if (!at) continue;
      const [px, py, pz] = at;
      await cam(h, `deck-parked-${tag}-close`, SHIP, [px - 7, py + 1.6, pz - 9], [px, py + 1.2, pz]);
      await cam(h, `deck-parked-${tag}-wheels-close`, SHIP, [px - 4, py + 0.5, pz - 6], [px, py + 0.3, pz - 2]);
      await cam(h, `deck-parked-${tag}-tail-close`, SHIP, [px - 6, py + 2.5, pz + 9], [px, py + 2, pz + 4]);
      await cam(h, `deck-parked-${tag}-from-the-deck-low`, SHIP, [px - 10, py + 0.4, pz], [px, py + 1.0, pz]);
    }
    // the Huey on its deck spot: round it, the skids and the tail rotor close up, the clearance probe
    await cam(h, 'deck-huey-front-quarter', '__G.heliC', [6, 0.8, -7], [0, -0.8, 0]);
    await cam(h, 'deck-huey-side', '__G.heliC', [8, 0.2, 0.5], [0, -0.8, 0]);
    await cam(h, 'deck-huey-rear', '__G.heliC', [-4, 1.2, 9], [0, -0.5, 0]);
    await cam(h, 'deck-huey-skids-close', '__G.heliC', [3.2, -1.0, -3.5], [0, -1.9, 0]);
    await cam(h, 'deck-huey-skids-front-low', '__G.heliC', [0, -1.2, -5.5], [0, -1.9, 0]);
    await cam(h, 'deck-huey-tail-rotor-close', '__G.heliC', [-3, 0.5, 9], [0, 0.2, 7]);
    await cam(h, 'deck-huey-rotor-head-close', '__G.heliC', [3.5, 2.2, -2], [0, 1.6, 0]);
    await cam(h, 'deck-huey-cargo-door-close', '__G.heliC', [4.5, -0.6, 0], [0, -0.7, 0]);
    await gap(h, 'the Huey on the deck', HUEY);
    // the deck vehicles (the fleet's M151 and M35)
    for (const [id, hi] of [['m151', 1.2], ['m35', 2.0]]) {
      // (pool.first() gives the home island's motor-pool one: the deck vehicles are the ones standing on the carrier)
      const ok = await h.eval(`(() => { const V = __G.pool.list.find(V => V.type === '${id}' && V.exists && V.sim && __G.war.shipAt(V.sim.pos[0], V.sim.pos[2]) === __G.war.carrier); if (!V) return 0; window.__V_${id} = V; return { model: !!V.model, pos: V.sim.pos.map(v => +v.toFixed(1)) }; })()`, 'deck ' + id);
      if (!ok) continue;
      await cam(h, `deck-${id}-front-quarter`, `__V_${id}`, [4, hi, -5], [0, 0.7, 0]);
      await cam(h, `deck-${id}-wheels-close`, `__V_${id}`, [2.6, 0.5, -2.2], [0, 0.35, 0.3]);
      await cam(h, `deck-${id}-rear`, `__V_${id}`, [-3, hi, 5], [0, 0.7, 0]);
      await cam(h, `deck-${id}-cab-close`, `__V_${id}`, [2.4, hi + 0.3, -1.2], [0, hi - 0.2, 0]);
      if (ok.model) await gap(h, `the ${id} on the deck`, `__V_${id}.model.group`); else await h.log(`${id} on the deck is a parked instance (no craft model): probed when driven in qa_tour_b`);
    }
    await off(h);
    // first person on the deck: the Huey's seat, out of the Huey, the lanes; third person at each
    await h.eval('(__G.cockpitCam = true, 1)'); await fp(h, 'fp-huey-cockpit-on-deck');
    await h.eval('(__G.cockpitCam = false, 1)');
    await onFoot();
    await fp(h, 'fp-out-of-the-huey'); await third('tp-out-of-the-huey');
    for (const [n, lx, lz, yr] of [['bow-street', 4.4, -30, 0], ['island-street', 6.6, 6, Math.PI], ['aft-lane', 3.8, 30, 0], ['cat-lane', -8.9, -20, 0], ['stbd-edge', 12.8, -22, 0], ['fantail', -4, 53, Math.PI], ['under-the-island', 5.5, 0, -Math.PI / 2], ['by-the-parked-tomcat', 6, 30, -Math.PI / 2], ['by-the-parked-hornet', 5, -40, -Math.PI / 2]]) {
      await h.eval(`__Q.at(${lx}, 8, ${lz}, ${yr})`); await fp(h, `fp-deck-${n}`); await third(`tp-deck-${n}`);
    }
    // the Marine looking down at his own feet and body on the deck, and at the deck edge
    await h.eval(`__Q.at(4.4, 8, -34, 0, -1.3)`); await fp(h, 'fp-deck-look-down-at-feet', { clear: false });
    await h.eval(`__Q.at(14.2, 8, -20, -Math.PI / 2, -0.6)`); await fp(h, 'fp-deck-edge-looking-over');
  }

  // ================================================================== the island: every room first and third person, the doors, the ladders
  if (P('island')) {
    await onFoot();
    // (doors set at once: a watertight door takes 0.9 s of dogs and a 1.8 s swing of game time, a few frames at SwiftShader's 1 fps)
    await h.eval('(() => { for (const k of ["port", "trunk", "hatch", "prifly"]) { const D = __DOORS.get("ALBATROSS#" + k); if (D) __DOORS.set(D, true); } return 1; })()');
    const spots = [
      ['island-door-outside', -3.6, 8, -1.0, -1.57, 0], ['fdc-board', -1.2, 8, -1.0, -1.57, -0.3], ['fdc-forward', 0.4, 8, -3.0, 0, -0.1], ['fdc-aft', 0.0, 8, -5.5, 3.14, -0.1], ['fdc-floor', 0.0, 8, -3.0, 0, -1.2],
      ['trunk-top', 0.75, 8, 0.3, 3.14, -0.4], ['stairs-up-o5', -0.55, 8, 0.8, 3.14, 0.4], ['stairs-up-o5-close', -0.55, 8, 0.3, 3.14, 0.1],
      ['ready-room', 0.5, 11.2, -1.0, 0, -0.1], ['ready-room-back', 0.5, 11.2, -6.0, 3.14, -0.1], ['ready-room-side', -1.6, 11.2, -3.0, -1.57, -0.1], ['ready-room-chairs-close', 0.0, 11.2, -3.5, 0, -0.5], ['ready-room-ceiling', 0.5, 11.2, -3.0, 0, 0.8],
      ['flag-plot', 1.6, 14.4, 2.0, 0.6, -0.2], ['flag-plot-fwd', 0.0, 14.4, -5.5, 3.14, -0.1], ['flag-plot-window', -1.6, 14.4, -2.0, 1.57, 0], ['flag-plot-table-close', 0.8, 14.4, 0.0, 0.6, -0.6],
      ['bridge', 0.2, 17.1, 1.0, 0, -0.08], ['bridge-at-the-wheel', -0.2, 17.1, -2.2, 0, -0.1], ['bridge-at-the-helm', -0.2, 17.1, -2.85, 0, -0.18], ['bridge-lee-helm', -0.2, 17.1, -2.85, -0.5, -0.45], ['bridge-port', -1.6, 17.1, -1.0, 0.5, -0.05], ['bridge-stbd', 1.7, 17.1, -1.5, -0.4, -0.05],
      ['bridge-sill-console', -1.0, 17.1, -4.9, 0.25, -0.62], ['bridge-deckhead', 0.4, 17.1, 2.4, 0, 0.5], ['bridge-captains-chair-close', -1.0, 17.1, -1.0, 0.9, -0.3],
      ['bridge-wing-port', -3.2, 17.15, -3.2, 1.57, -0.1], ['bridge-wing-stbd', 3.2, 17.15, -4.6, -1.57, -0.1], ['bridge-wing-port-down', -3.2, 17.15, -3.2, 1.57, -0.7],
      ['top-deck', 0.8, 21.35, -4.5, 3.14, -0.2], ['top-deck-fwd', 0.0, 21.35, -2.0, 0, -0.3], ['top-deck-hatch-close', 1.6, 21.35, 1.0, 3.14, -0.7],
      ['prifly-over-the-deck', -2.35, 21.3, 2.55, 1.57 + 0.15, -0.62], ['prifly-to-the-groove', -2.35, 21.3, 2.55, 1.57 + 0.95, -0.45], ['prifly-status-board', -1.0, 21.3, 1.2, 3.14, -0.1], ['prifly-boss-chair-close', -1.6, 21.3, 1.6, 1.57, -0.45],
      ['catwalk-o7', -3.0, 14.45, 2.0, 0, -0.1], ['catwalk-o7-down', -3.0, 14.45, -4.0, 1.57, -0.5],
    ];
    const F = from();   // QA_FROM=<spot> resumes an interrupted island run at that spot
    for (const [n, tx, y, tz, yr, p] of spots) {
      if (!F(n)) continue;
      await h.eval(`(__G.marine.view = 'first', __Q.tw(${tx}, ${y}, ${tz}, ${yr}, ${p}))`);
      await fp(h, 'in-' + n, { clear: !/close|floor|ceiling|deckhead|groove/.test(n) }); await h.eval('__Q.loc()');   // (groove: the spot stands at the Boss's elbow, 0.76 m, on purpose)
      if (/ready-room$|flag-plot$|bridge$|fdc-board|top-deck$|bridge-wing-port$|prifly-status-board|catwalk-o7$/.test(n)) await third('in-' + n + '-third');
    }
    // the doors shut, from outside and inside (the island door from the deck, the trunk door, the hatch)
    await h.eval('(() => { for (const k of ["port", "trunk", "hatch"]) { const D = __DOORS.get("ALBATROSS#" + k); if (D) __DOORS.set(D, false); } return 1; })()');
    await h.wait(900);
    await h.expect('["port", "trunk", "hatch"].every(k => { const D = __DOORS.get("ALBATROSS#" + k); return !D || D.a === 0; })', 'the island door, the trunk door and the hatch shut');
    await h.eval(`__Q.tw(-8.5, 8, -2.5, -1.57 + 0.15, 0.12)`); await fp(h, 'island-door-shut-from-the-deck');
    await h.eval(`__Q.tw(-3.4, 8, -1.0, -1.57, 0)`); await fp(h, 'island-door-shut-close');
    await h.eval(`__Q.tw(0.75, 8, 0.2, 3.14, -0.2)`); await fp(h, 'trunk-door-shut-close');
    await h.eval('(() => { for (const k of ["port", "trunk", "hatch"]) { const D = __DOORS.get("ALBATROSS#" + k); if (D) __DOORS.set(D, true); } return 1; })()');
  }

  // ================================================================== the hangar deck
  if (P('hangar')) {
    await onFoot();
    for (const [n, lx, lz, yr, p] of [['hangar-fwd', 0, -30, 3.14, -0.05], ['hangar-mid', 2, 0, 0, -0.05], ['hangar-aft', -3, 44, 0, -0.05], ['hangar-lift1', 9, -17, -1.57, 0], ['hangar-lift3', -9, -31, 1.57, 0], ['hangar-booth', -7, 4, 1.57, -0.1], ['hangar-engines', -4, -16, 1.57, -0.1], ['hangar-deckhead', 2, 0, 0, 0.9], ['hangar-floor', 2, 0, 0, -1.2], ['hangar-wall-close', -9, 10, 1.57, -0.1], ['hangar-aircraft-close', 0, -20, 3.14, -0.1]]) {
      await h.eval(`(__G.marine.view = 'first', __Q.at(${lx}, 4.25, ${lz}, ${yr}, ${p}))`);
      await fp(h, 'in-' + n, { clear: !/floor|deckhead|close/.test(n) });
      if (/hangar-mid|hangar-lift1|hangar-aft/.test(n)) await third('in-' + n + '-third');
    }
    await h.eval('(__G.war.carrier.parts.lift(0, "down"), __G.war.carrier.parts.lift(2, "down"), 1)');
    await h.waitFor('__G.war.carrier.parts.lifts[0].y < 4.3', 300000);   // (9 s of game time a trip: 90+ frames)
    await h.eval(`__Q.at(18, 4.25, -17, 1.57, 0)`); await fp(h, 'in-on-lift1-down-looking-in'); await third('in-on-lift1-down-third');
    await cam(h, 'ext-lift1-down-from-the-sea', SHIP, [40, 7, -6], [12, 5, -18]); await cam(h, 'ext-lift1-down-close', SHIP, [22, 6, -12], [16, 4.5, -17]); await off(h);
    await h.eval('(__G.war.carrier.parts.lift(0, "up"), __G.war.carrier.parts.lift(2, "up"), 1)');
    await h.waitFor('__G.war.carrier.parts.lifts[0].y > 7.5', 300000);
  }

  // ================================================================== the F-14: pilot, RIO, outside on the cat, the trap, climbing out
  if (P('tomcat')) {
    await toHeli();
    await h.key('tap', 'Digit8'); await h.waitFor('__G.G.craft === "tomcat"', 15000); await h.wait(1500);
    await h.expect('__G.tomcatC.TP.A.cat && __G.tomcatC.TP.A.cat.state === "hold"', 'the Tomcat on cat 1');
    await h.eval('(window.T = __G.tomcatC.TP, window.A = T.A, __G.cockpitCam = true, window.__cc0 = T.cockpitCam, T.cockpitCam = (cam, dt, head) => { if (window.__hy) { head.yaw = __hy[0]; head.pitch = __hy[1]; } return __cc0(cam, dt, head); }, 1)');
    const tl = async (name, y, p) => { await h.eval(`(window.__hy = [${y}, ${p}], 1)`); await h.wait(700); await h.shot(name); };
    await h.eval('(window.__hy = [0, 0], 1)'); await fp(h, 'tomcat-pilot-ahead');
    for (const [n, y, p] of [['panel', 0, -0.4], ['left-console', 0.95, -0.7], ['right-console', -0.95, -0.7], ['left-rail', 1.5, -0.15], ['right-rail', -1.5, -0.15], ['canopy-up', 0, 0.75], ['lap', 0, -1.05], ['rio-over-left-shoulder', 2.45, -0.15], ['rio-over-right-shoulder', -2.45, -0.15]]) await tl('tomcat-pilot-' + n, y, p);
    await h.eval('(__G.crafts.cycleSeat(1), 1)'); await h.wait(600); await h.expect('__G.crafts.seat === 1', 'the RIO seat');
    await h.eval('(window.__hy = [0, 0], 1)'); await fp(h, 'tomcat-rio-ahead');
    for (const [n, y, p] of [['panel', 0, -0.45], ['left', 1.4, -0.1], ['right', -1.4, -0.1], ['canopy-up', 0, 0.7], ['pilot-close', 0, 0.12], ['lap', 0, -1.0], ['behind', 3.0, -0.1]]) await tl('tomcat-rio-' + n, y, p);
    // the crew figures against the furniture (ngc/qa-sweep, Sol's CDX-20261106-006 adoption): the seated person's pelvis bottom
    // against the GRU-7A pan (seat() cushion tops 0.33 pilot / 0.38 RIO in the cockpit frame), the helmet top against the
    // canopy glass straight above it (an upward ray against the model's glass), the head against the headbox
    // (box 0.38 x 0.2 x 0.24 at seat z + 0.2: pilot z -5.07..-4.83, y 0.83..1.03; RIO z -3.82..-3.58, y 0.88..1.08)
    await h.eval(`(() => { const T3 = __G.THREE, C = T.cockpit, g = C.group, model = T.model.group, out = {};
      const glass = []; model.traverse(o => { if (/canopyGlass|wsGlass|canopyAft/.test(o.name)) glass.push(o); });
      for (const [n, pan] of [['pilotPerson', 0.33], ['rioPerson', 0.38]]) { const ms = []; g.traverse(o => { if (o.name === n) ms.push(o); }); const m = ms.find(o => o.visible) || ms[0]; if (!m) { out[n] = 'absent'; continue; }
        const pos = m.geometry.attributes.position; let pelvis = 9, headTop = -9, hz = 0, hx = 0; for (let i = 0; i < pos.count; i++) { const x = pos.getX(i), y = pos.getY(i), z = pos.getZ(i); if (Math.abs(x) < 0.12 && Math.abs(z) < 0.12 && y < pelvis) pelvis = y; if (y > headTop) { headTop = y; hz = z; hx = x; } }
        const topL = new T3.Vector3(hx, headTop, hz).applyMatrix4(m.matrix), top = topL.clone(); m.parent.localToWorld(top);
        const up = new T3.Vector3(0, 1, 0).applyQuaternion(model.getWorldQuaternion(new T3.Quaternion()));
        const rc = new T3.Raycaster(top, up, 0, 2.5), hits = []; for (const o of glass) o.raycast(rc, hits);
        out[n] = { origin: m.position.toArray().map(v => +v.toFixed(2)), pelvisBottomY: +(m.position.y + pelvis).toFixed(3), panTopY: pan, onPan: +(m.position.y + pelvis - pan).toFixed(3), helmetTop: topL.toArray().map(v => +v.toFixed(3)), glassAboveHelmet: hits.length ? +Math.min(...hits.map(h => h.distance)).toFixed(3) : null, variants: ms.length }; }
      return out; })()`, 'crew figures vs pan / canopy / headbox (cockpit frame)');
    await h.expect("(() => { const C = T.cockpit; let m = null; C.group.traverse(o => { if (o.name === 'pilotPerson') m = o; }); if (!m) return true; const pos = m.geometry.attributes.position; let top = -9, hz = 0; for (let i = 0; i < pos.count; i++) { const y = pos.getY(i); if (y > top) { top = y; hz = pos.getZ(i); } } const y = m.position.y + top, z = m.position.z - hz; return !(y > 0.83 && z > -5.07 && z < -4.83); })()", "the pilot person's helmet is not inside the headbox");
    await h.eval('(__G.crafts.cycleSeat(1), window.__hy = null, 1)'); await h.wait(400);
    // outside on the cat
    await h.eval('(__G.cockpitCam = false, T.snapChase(), 1)'); await h.wait(1200); await h.shot('tomcat-chase-on-the-cat');
    const H0 = await h.eval('A.pos.y - (__G.war.carrier.p.y + 8)', 'Tomcat CG height over the deck');
    const TC = '__G.crafts.get("tomcat")', d = -H0;
    await cam(h, 'tomcat-ext-front-quarter', TC, [12, 2.5, -16], [0, 0.3, 0]);
    await cam(h, 'tomcat-ext-side', TC, [16, 1.0, 1], [0, 0.3, 0]);
    await cam(h, 'tomcat-ext-rear-quarter', TC, [-10, 3, 14], [0, 0.6, 0]);
    await cam(h, 'tomcat-ext-nose-gear-shuttle-close', TC, [-2.8, d + 1.0, -10.5], [0, d + 0.3, -6.8]);
    await cam(h, 'tomcat-ext-main-gear-close', TC, [4.5, d + 0.9, -2.5], [1.6, d + 0.2, 0.3]);
    await cam(h, 'tomcat-ext-canopy-crew-close', TC, [3.6, 1.3, -8], [0, 0.6, -5]);
    await cam(h, 'tomcat-ext-canopy-crew-side', TC, [4.5, 0.9, -5.5], [0, 0.6, -5.5]);
    await cam(h, 'tomcat-ext-from-the-deck-ahead', TC, [-1.5, d + 1.6, -24], [0, -0.3, 0]);
    await cam(h, 'tomcat-ext-underside-stores', TC, [4, d + 0.4, 4], [0, -0.8, -2]);
    await gap(h, 'the Tomcat on the cat', 'T.model.group');
    await off(h);
    // the trap: 450 m astern on the glideslope, gear / flaps / hook, flown on 15 units (tomcat.mjs's approach pilot)
    await h.eval(`(() => {
      const c = __G.war.carrier, FD = T.FD; c.path = [];
      { const clear = y => { for (let lz = 40; lz <= 560; lz += 8) for (const lx of [-20, -2.5, 15]) { const co = Math.cos(y), si = Math.sin(y); if (__G.terrainH(c.p.x + lx * co + lz * si, c.p.z - lx * si + lz * co) > -0.5) return false; } return true; };
        for (let k = 0; k < 36; k++) { const y = c.yaw + (k % 2 ? 1 : -1) * Math.ceil(k / 2) * Math.PI / 18; if (clear(y)) { c.yaw = y; c.w = 0; break; } } }
      const aimZ = 41 - 8.0, gs = 3.5 * Math.PI / 180, dist = 450, aoa = 10.5 * Math.PI / 180;
      const loc = (x, z) => { const co = Math.cos(c.yaw), si = Math.sin(c.yaw), dx = x - c.p.x, dz = z - c.p.z; return [dx * co - dz * si, dx * si + dz * co]; };
      const toW = (lx, lz) => { const co = Math.cos(c.yaw), si = Math.sin(c.yaw); return [c.p.x + lx * co + lz * si, c.p.z - lx * si + lz * co]; };
      const [x, z] = toW(-2.5, aimZ + dist);
      A.reset(x, 0, z, c.yaw, { running: true, airborne: true, alt: 8 + 2.4 + Math.tan(gs) * dist - 2.38, speed: 34 + c.speed });
      A.gear = A.gearCmd = 1; A.flapSel = 2; A.surf.flap = 1; A.hook = A.hookCmd = 1; A.sweep = 20; A.fuel = 2500; for (const e of A.eng) e.n = 0.85;
      A.stores.forEach((s, i) => s.on = i < 2); T.sweep.mode = 'AUTO'; T.hudAuto = true; FD.reset(); FD.gi = 0;
      let thrI = 0.55; window.__trap = null;
      T.autopilot = (A, dt) => {
        for (const e of A.events) if (e.e === 'trap') window.__trap = e.wire;
        const o = { pitch: 0, roll: 0, yaw: 0, throttle: [0, 0], brakeL: 0, brakeR: 0 };
        if (A.trapWire || A.wire) { const t = A.wire && A.wire.held === 0 ? 0.8 : 0; o.throttle = [t, t]; T.thr = t; if (!A.wire) o.brakeL = o.brakeR = 1; return o; }
        if (A.onGround) { o.throttle = [0.8, 0.8]; return o; }
        const [lx, lz] = loc(A.pos.x, A.pos.z), R = lz - aimZ, yDes = 8 + 2.4 + Math.tan(gs) * Math.max(0, R);
        const vyDes = -Math.tan(gs) * 28 + 0.25 * (yDes - A.pos.y), aerr = A.alpha - aoa;
        thrI = Math.max(0, Math.min(0.79, thrI + aerr * 0.8 * dt)); const t = Math.max(0, Math.min(1, thrI + aerr * 3)); T.thr = t;
        o.throttle = [t, t]; o.pitch = FD.pitchFor(Math.cos(A.attitude().pitch) + 0.12 * (vyDes - A.vel.y), dt);
        const vx = A.vel.x * Math.cos(c.yaw) - A.vel.z * Math.sin(c.yaw);
        o.roll = Math.max(-1, Math.min(1, (-(lx + 2.5) * 0.01 - vx * 0.04 - A.attitude().roll) * 1.5 - A.w.x * 0.2));
        return o;
      };
      return 1; })()`);
    await h.eval('(__G.cockpitCam = true, 1)'); await h.wait(2500); await h.shot('tomcat-approach-cockpit');
    await h.eval('(__G.cockpitCam = false, T.snapChase(), 1)'); await h.wait(1500); await h.shot('tomcat-approach-chase');
    await h.waitFor('A.trapWire > 0 || !T.alive', 600000);
    await h.eval('({ wire: A.trapWire, alive: T.alive, loss: T.lastLoss })', 'the trap');
    await h.wait(500); await h.shot('tomcat-trap-chase');
    await h.waitFor('T.stoppedOnDeck() || !T.alive', 300000);
    await h.expect('T.alive && A.trapWire > 0 && T.stoppedOnDeck()', 'trapped and stopped on the deck');
    await h.eval('(T.autopilot = null, __G.cockpitCam = true, 1)'); await h.wait(1200); await h.shot('tomcat-trapped-cockpit');
    await cam(h, 'tomcat-trapped-hook-close', TC, [6, d + 1.2, 7], [0, d + 0.3, 5]);
    await cam(h, 'tomcat-trapped-side', TC, [16, 1.5, 2], [0, 0.3, 0]);
    await cam(h, 'tomcat-trapped-gear-close', TC, [4.5, d + 0.9, -2.5], [1.6, d + 0.2, 0.3]);
    await gap(h, 'the Tomcat trapped on the deck', 'T.model.group');
    await off(h);
    await h.eval('(T.cockpitCam = __cc0, 1)');
    // climbing out (Y at the ladder) and the parked jet from the deck
    await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
    await fp(h, 'fp-tomcat-parked-from-the-ladder'); await third('tp-tomcat-parked-from-the-ladder');
    await toHeli();
  }

  // ================================================================== the F/A-18: cockpit on the cat, outside, from the deck
  if (P('hornet')) {
    await toHeli();
    await h.key('tap', 'Digit5'); await h.waitFor('__G.G.craft === "jet"', 15000); await h.wait(1500);
    await h.expect('!!__G.JP.J.cat', 'the Hornet on the cat');
    await h.eval('(__G.cockpitCam = true, 1)');
    await look(h, 0, -0.02, 900); await fp(h, 'hornet-pilot-hud');
    for (const [n, y, p] of [['panel', 0, -0.55], ['left-console', 1.15, -0.95], ['right-console', -1.15, -0.95], ['left-rail', 1.6, -0.1], ['right-rail', -1.6, -0.1], ['canopy-up', 0, 0.75], ['lap', 0, -1.05], ['behind', 3.0, -0.2]]) { await look(h, y, p); await h.shot('hornet-pilot-' + n); }
    await unhold(h);
    await h.eval('(__G.cockpitCam = false, __G.JP.snapChase(), 1)'); await h.wait(1200); await h.shot('hornet-chase-on-the-cat');
    const JC = '__G.crafts.get("jet")', jd = -(await h.eval('__G.JP.J.pos.y - (__G.war.carrier.p.y + 8)', 'Hornet CG height over the deck'));
    await cam(h, 'hornet-ext-front-quarter', JC, [10, 2.5, -14], [0, 0, 0]);
    await cam(h, 'hornet-ext-side', JC, [13, 1, 0], [0, 0, 0]);
    await cam(h, 'hornet-ext-rear-quarter', JC, [-8, 3, 12], [0, 0.5, 0]);
    await cam(h, 'hornet-ext-nose-gear-shuttle-close', JC, [-2.4, jd + 1.0, -8.5], [0, jd + 0.3, -5.5]);
    await cam(h, 'hornet-ext-main-gear-close', JC, [4, jd + 0.9, -1], [1.5, jd + 0.2, 0.5]);
    await cam(h, 'hornet-ext-canopy-pilot-close', JC, [3, 1.2, -6], [0, 0.5, -3.5]);
    await cam(h, 'hornet-ext-from-the-deck-ahead', JC, [-1.5, jd + 1.6, -20], [0, -0.3, 0]);
    await gap(h, 'the Hornet on the cat', '__G.JP.model.group');
    await off(h);
    await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
    await fp(h, 'fp-hornet-parked-from-the-deck'); await third('tp-hornet-parked-from-the-deck');
    await toHeli();
  }

  // ================================================================== the CH-46: cockpit, the cabin empty and with the squad seated, outside
  if (P('ch46')) {
    await toHeli();
    await h.eval('(__G.G.mat = 1000, __G.commander.deploy("ch46", "ship"), 1)'); await h.waitFor('__G.G.craft === "ch46"', 20000); await h.wait(1500);
    const C = '__G.ch46C';
    await h.eval(`(${C}.view = 'cockpit', ${C}.lookAt(0, 0), 1)`); await fp(h, 'ch46-cockpit-ahead');
    for (const [n, y, p] of [['panel', 0, -0.5], ['overhead', 0.4, 1.0], ['left', 1.4, -0.1], ['right', -1.4, -0.1], ['behind', 3.0, -0.2], ['lap', 0, -1.05]]) { await h.eval(`(${C}.lookAt(${y}, ${p}), 1)`); await h.wait(700); await h.shot('ch46-cockpit-' + n); }
    await h.eval(`(${C}.view = 'cabin', ${C}.lookAt(0, 0), 1)`); await fp(h, 'ch46-cabin-forward');
    for (const [n, y, p] of [['aft-ramp', Math.PI, -0.1], ['left-wall', 1.57, -0.2], ['right-wall', -1.57, -0.2], ['floor', 0, -1.0], ['roof', 0, 0.9]]) { await h.eval(`(${C}.lookAt(${y}, ${p}), 1)`); await h.wait(700); await h.shot('ch46-cabin-' + n); }
    // the stick boards: R ramp down, B calls them
    await h.key('tap', 'KeyR'); await h.waitFor(`${C}.P.ramp > 0.95`, 300000);
    await h.eval(`(${C}.lookAt(Math.PI, -0.15), 1)`); await h.wait(800); await h.shot('ch46-cabin-ramp-down');
    await h.key('tap', 'KeyB'); await h.wait(600);
    if (await h.eval(`!!(${C}.troops && ${C}.troops.state === 'boarding')`)) {
      await h.waitFor(`${C}.troops.state === 'aboard'`, 900000); await h.wait(1000);
      await h.eval(`({ marines: ${C}.P.marines })`, 'the squad aboard');
      for (const [n, y, p] of [['aft-squad', Math.PI, -0.1], ['left-seats-squad', 0.9, -0.25], ['right-seats-squad', -0.9, -0.25], ['forward-squad', 0, -0.1]]) { await h.eval(`(${C}.lookAt(${y}, ${p}), 1)`); await h.wait(700); await h.shot('ch46-cabin-' + n); }
      await camObj(h, 'ch46-cabin-from-the-ramp-squad', `${C}.model.group`, [0, -0.2, 4.2], [0, -0.8, -3.5]);
      await camObj(h, 'ch46-cabin-seated-marine-close', `${C}.model.group`, [0.1, -0.45, -2.2], [-0.85, -0.75, -2.6]);
      await camObj(h, 'ch46-cabin-seated-marines-feet', `${C}.model.group`, [0.0, -0.75, 0.5], [-0.8, -1.05, -1.5]);
      await off(h);
    }
    await h.key('tap', 'KeyR'); await h.waitFor(`${C}.P.ramp < 0.05`, 300000);
    await h.eval(`(${C}.view = 'chase', ${C}.orbitTo(2.2, 0.15, 26), 1)`); await h.wait(1200); await h.shot('ch46-chase');
    await cam(h, 'ch46-ext-front-quarter', C, [9, 1.5, -13], [0, -0.3, 0]);
    await cam(h, 'ch46-ext-side', C, [14, 0.5, 0], [0, -0.3, 0]);
    await cam(h, 'ch46-ext-rear-ramp', C, [-5, 1, 13], [0, -0.5, 4]);
    await cam(h, 'ch46-ext-nose-gear-close', C, [2.5, -1.0, -5.5], [0.8, -1.9, -4.3]);
    await cam(h, 'ch46-ext-main-gear-close', C, [3, -1.0, 3], [1.5, -1.9, 2.8]);
    await cam(h, 'ch46-ext-rotor-heads-close', C, [6, 3, -2], [0, 1.5, -3.5]);
    await gap(h, 'the CH-46 on the deck', `${C}.model.group`);
    await off(h);
    await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
    await fp(h, 'fp-ch46-from-the-deck'); await third('tp-ch46-from-the-deck');
    await toHeli();
  }

  // ================================================================== the UH-1H: pilot, copilot, the troop seats, the cabin full, outside
  if (P('huey')) {
    await toHeli();
    await h.eval('(__G.cockpitCam = true, 1)');
    await look(h, 0, 0, 900); await fp(h, 'huey-pilot-ahead');
    for (const [n, y, p] of [['instruments', 0.18, -0.42], ['pilot-and-centre', -0.45, -0.3], ['pedestal', 0.72, -0.95], ['overhead', 1.45, 0.55], ['collective', 1.5, -0.95], ['right-door', -1.4, -0.1], ['left-door-copilot', 1.9, -0.05], ['chin-bubble', 0.05, -1.1], ['cargo-left', 2.5, -0.2], ['cargo-right', -2.5, -0.2], ['lap', 0, -1.2]]) { await look(h, y, p); await h.shot('huey-pilot-' + n); }
    await unhold(h);
    // the copilot's seat: the design eye (HUEY_EYE 0.55, 0.16, -1.95) mirrored to the left seat, in the cockpit group
    await camObj(h, 'huey-copilot-ahead', '__G.cockpit.group', [-0.55, 0.16, -1.95], [-0.55, -0.1, -6]);
    await camObj(h, 'huey-copilot-at-the-pilot', '__G.cockpit.group', [-0.55, 0.16, -1.95], [0.7, -0.1, -1.6]);
    await camObj(h, 'huey-copilot-lap', '__G.cockpit.group', [-0.55, 0.16, -1.95], [-0.55, -0.8, -2.4]);
    await camObj(h, 'huey-copilot-overhead', '__G.cockpit.group', [-0.55, 0.16, -1.95], [-0.3, 1.0, -2.1]);
    await camObj(h, 'huey-copilot-left-door', '__G.cockpit.group', [-0.55, 0.16, -1.95], [-3, 0.0, -1.9]);
    await off(h);
    // the troop seats (no troops yet): the player in each, first person and seen from outside
    await onFoot();
    const back = `(() => { const d = __G.crafts.toWorld(__G.heliC, [2.6, -1.84, -0.3]); __G.foot.spawnAt({ x: d.x, y: d.y + 0.3, z: d.z, yaw: d.yaw + Math.PI / 2 }); return __G.crafts.control('foot', 0, 'ride'); })()`;
    await h.eval(back); await h.wait(800);
    await h.eval(`__G.crafts.get('ride') && __G.crafts.get('ride').seats.map(s => s.label)`, 'ride seats');
    for (const k of [2, 4, 5, 8, 10]) {
      if (await h.eval(`__G.crafts.control('ride', ${k}, 'door')`)) {
        await fp(h, 'huey-ride-seat-' + k);
        await h.eval("(__G.crafts.active.key('KeyV'), 1)"); await h.wait(900); await h.shot('huey-ride-seat-' + k + '-outside');
        await h.eval("(__G.crafts.active.key('KeyV'), 1)"); await h.eval(back); await h.wait(500);
      }
    }
    // the cabin full: on the home pad, '.' calls a squad from the barracks; they ride on the bench and in the doors
    await toHeli();
    await h.eval(`(() => { const p = __G.PAD; __G.H.reset(new __G.THREE.Vector3(p.x, __G.groundY(p.x, p.z) + 2, p.z), 0.3, true, 1); __G.HI.setCollective(0); __G.G.heliColl = 0; __G.G.mat = Math.max(__G.G.mat, 500); return 1; })()`);
    await h.waitFor('__G.H.landed', 30000); await h.wait(800);
    await h.key('tap', 'Period'); await h.wait(500);
    if (await h.eval('!!(__G.airlift.troops && __G.airlift.troops.st === "boarding")')) {
      await h.waitFor('__G.airlift.troops && __G.airlift.troops.st === "aboard"', 900000); await h.wait(1200);
      await h.eval('({ aboard: __G.airlift.troops.aboard(), kg: __G.airlift.mass() })', 'the squad aboard');
      const al = async (name, p, l) => { await h.eval(`(__G.airlift.camLocal = [${JSON.stringify(p)}, ${JSON.stringify(l)}], 1)`); await h.wait(900); await h.shot(name); };
      await al('huey-troops-aboard-right-door', [6.5, 0.6, -0.4], [0, -0.8, -0.3]);
      await al('huey-troops-aboard-left-door', [-4.2, 1.2, -1.6], [0, -0.8, -0.2]);
      await al('huey-troops-from-the-cockpit-aft', [0.05, 0.3, -1.75], [0, -0.75, 0.1]);
      await al('huey-door-gunner-close', [1.3, -0.2, 1.0], [-0.8, -0.6, 0.36]);
      await al('huey-crew-chief-close', [-1.3, -0.2, 1.0], [0.8, -0.6, 0.36]);
      await al('huey-aft-bench-close', [0.6, -0.3, -0.9], [0, -0.7, 1.3]);
      await al('huey-door-place-close', [2.4, -0.7, -1.0], [0.98, -1.0, -1.0]);
      await al('huey-well-seat-close', [0.3, -0.3, 0.9], [-0.8, -0.7, -0.06]);
      await al('huey-cabin-floor-feet', [1.0, -0.9, -0.2], [-0.5, -1.1, 0.8]);
      await h.eval('(__G.airlift.camLocal = null, 1)');
      await h.eval('(__G.cockpitCam = true, 1)'); await look(h, 2.5, -0.2, 800); await h.shot('huey-pilot-cabin-full-left'); await look(h, -2.5, -0.2); await h.shot('huey-pilot-cabin-full-right'); await unhold(h);
    }
    await h.eval('(__G.cockpitCam = false, 1)'); await h.wait(1200); await h.shot('huey-chase-on-the-pad');
    await cam(h, 'huey-pad-front-quarter', '__G.heliC', [6, 0.8, -7], [0, -0.8, 0]);
    await cam(h, 'huey-pad-skids-close', '__G.heliC', [3.2, -1.0, -3.5], [0, -1.9, 0]);
    await cam(h, 'huey-pad-doors-close', '__G.heliC', [5, -0.5, 0.2], [0, -0.7, 0]);
    await gap(h, 'the Huey on the home pad', HUEY);
    await off(h);
  }

  // ================================================================== the enemy fleet, a freighter, an LCM-8 with an M113 aboard
  // QA_PART=kraken: the KRAKEN's shots and her deck probe only (the fleet part's first half)
  if (P('fleet') || P('kraken')) {
    await toHeli();
    // the enemy's ships are drawn only where the fog of war is lifted (war.js: mesh.visible = fog.visibleAt): lifted
    // for the fleet shots (a first run without it photographed empty sea), put back after
    await h.eval('(window.__fog0 = __G.fog.enabled, __G.fog.enabled = false, 1)');
    await h.eval(HOVER('__G.war.enemyCarrier.p.x + 150', '__G.war.enemyCarrier.p.z + 150', 80, 0)); await h.wait(3000);
    const K = '__G.war.enemyCarrier';
    await h.expect('__G.war.enemyCarrier.mesh.visible', 'the KRAKEN is drawn');
    for (const [n, p, t] of [['kraken', [110, 50, 90], [0, 8, 0]], ['kraken-deck', [-40, 20, -60], [5, 12, 10]], ['kraken-waterline', [60, 4, 30], [0, 6, 0]], ['kraken-island-close', [30, 16, -5], [0, 14, 5]], ['kraken-deck-close', [8, 12, -30], [0, 9, 0]], ['kraken-stern', [5, 10, 110], [0, 8, 0]], ['kraken-bow-low', [0, 6, -120], [0, 8, 0]]]) await cam(h, n, K, p, t);
    // the painted flight deck (kraken.js buildDeck, ngc/qa-sweep): parts.deck found, its top at DECK + 0.01 = 8.01 over
    // her waterline; then the same close shot with the mesh put back where the swallowed statement had left it (y 0)
    const KD = `(() => { const k = __G.war.enemyCarrier, d = k.parts.deck; if (!d) return null; const p = d.getWorldPosition(new __G.THREE.Vector3()); return { name: d.name, localY: +d.position.y.toFixed(3), overWaterline: +(p.y - k.p.y).toFixed(3) }; })()`;
    await h.eval(KD, 'KRAKEN flight deck mesh (parts.deck)');
    await h.expect(`(() => { const r = ${KD}; return !!r && Math.abs(r.localY - 8.01) < 0.02; })()`, 'the KRAKEN\'s painted flight deck is found and lies on her deck (local y 8.01)');
    await h.eval('(window.__kd = __G.war.enemyCarrier.parts.deck.position.y, __G.war.enemyCarrier.parts.deck.position.y = 0, 1)');
    await cam(h, 'kraken-deck-close-old-placement-y0', K, [8, 12, -30], [0, 9, 0]);
    await h.eval('(__G.war.enemyCarrier.parts.deck.position.y = window.__kd, 1)');
    if (!P('fleet')) { await off(h); await h.eval('(clearInterval(window.__hold), __G.fog.enabled = window.__fog0, 1)'); }
  }
  if (P('fleet')) {
    await h.eval(`(() => { const W = __G.war, k = W.enemyCarrier, [x, z] = __G.nav.nearestWater(k.p.x - 320, k.p.z + 220); const b = W.battleship || W.makeShip('battleship', 2, x, z, 0.4); b.path = []; b.repath = 99; b.speed = 0; if (b.v) b.v.set(0, 0, 0); window.__bb = b;
      const [x2, z2] = __G.nav.nearestWater(k.p.x + 320, k.p.z - 260); const f = W.makeShip('freighter', 2, x2, z2, -0.5); f.cargo = 10; f.repath = 99; f.speed = 0; f.path = []; window.__box = f; return [Math.round(x), Math.round(z), Math.round(x2), Math.round(z2)]; })()`, 'LEVIATHAN and freighter');
    await h.wait(2500);
    for (const [n, p, t] of [['leviathan-bow-quarter', [90, 30, -110], [0, 8, 0]], ['leviathan-beam', [120, 12, 0], [0, 10, 0]], ['leviathan-deck-turrets', [10, 16, -60], [0, 10, 0]], ['leviathan-superstructure-close', [35, 20, 10], [0, 18, 0]], ['leviathan-stern', [-20, 12, 100], [0, 8, 0]], ['leviathan-waterline-close', [40, 3, -40], [0, 5, -20]]]) await cam(h, n, '__bb', p, t);
    for (const [n, p, t] of [['freighter', [60, 28, 55], [0, 6, 0]], ['freighter-bow', [-20, 8, -40], [0, 6, 0]], ['freighter-deck-close', [10, 12, 10], [0, 6, -20]], ['freighter-bridge-close', [20, 14, 40], [0, 12, 28]]]) await cam(h, n, '__box', p, t);
    await h.eval('(__G.G.mat = 999, __G.deliverArmour("m113"), __G.armDelivery.runs.length)', 'LCM-8 runs');
    if (await h.eval('__G.armDelivery.runs.length > 0')) {
      await h.wait(2500); await h.eval('(window.__lcm = __G.armDelivery.runs[0].P, 1)');
      await h.eval(HOVER('__lcm.p.x + 70', '__lcm.p.z + 70', 45, 0)); await h.wait(3000);
      for (const [n, p, t] of [['lcm8', [12, 6, 16], [0, 1, 0]], ['lcm8-well', [-3, 5, 12], [0, 1, -4]], ['lcm8-bow-ramp', [0, 3, -18], [0, 1, -4]], ['lcm8-wheelhouse-close', [6, 4, 8], [0, 2.5, 6]], ['lcm8-m113-in-the-well-close', [3, 3, 2], [0, 0.8, -3]], ['lcm8-waterline', [14, 1.5, 0], [0, 0.8, 0]]]) await cam(h, n, '__lcm', p, t);
    }
    await off(h); await h.eval('(clearInterval(window.__hold), __G.fog.enabled = window.__fog0, 1)');
  }

  // ================================================================== the pause menu
  if (P('menu')) {
    await h.key('tap', 'Escape'); await h.wait(400);
    await h.expect("__G.G.state === 'paused' && document.getElementById('menu').classList.contains('on')", 'the pause menu');
    await h.shot('menu-pause');
    await h.key('tap', 'ArrowDown'); await h.key('tap', 'ArrowDown'); await h.wait(150); await h.key('tap', 'Enter'); await h.wait(300);
    await h.eval('({ sel: __G.menu.sel, confirm: __G.menu.confirm, items: __G.menu.items.map(i => i.id) })', 'the menu');
    await h.shot('menu-confirm');
    await h.key('tap', 'Escape'); await h.wait(300); if (await h.eval("__G.G.state !== 'play'")) await h.key('tap', 'Escape');
    await h.waitFor("__G.G.state === 'play'", 5000);
  }

  // ================================================================== the title screen
  if (P('title')) {
    await h.goto('?debug&res=0.6'); await h.waitFor("window.__G && __G.G.state==='title'", 30000); await h.wait(1500);
    await h.shot('title-screen'); await h.notblank();
    await h.eval("(document.querySelector('#howto summary').click(), 1)"); await h.wait(800); await h.shot('title-howto-open');
  }
  await h.eval(`(() => { const r = __G.renderer.info.render; return { calls: r.calls, tris: r.triangles, fps: document.getElementById('dbg') && document.getElementById('dbg').textContent }; })()`);
}
