// LOOK-CARRIER (ngc/look-carrier): the ALBATROSS's player views after the blueprint rebuild - the angled deck on foot,
// the navigation bridge (helm, lee helm, sill console, radar repeaters), Primary Flight Control (in by its door from
// the island top), the hangar deck. Reuses interiors.mjs's helpers. node snap.mjs scenes/lookcarrier.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.6');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 30000);
  await h.eval(`(window.__F = {
    loc: () => { const c = __G.war.carrier, W = __G.foot.W; const s = __G.GR.toShip(c, W.x, W.y, W.z); return { tx: +(s.x - 10.5).toFixed(2), tz: +(s.z - 6).toFixed(2), y: +s.y.toFixed(2) }; },
    place: (tx, y, tz, yawRel) => { const c = __G.war.carrier, w = __G.GR.toWorld(c, 10.5 + tx, 6 + tz); const ok = __G.foot.spawnAt({ x: w.x, y: c.p.y + y, z: w.z, yaw: c.yaw + yawRel }); __G.marine.aim(c.yaw + yawRel, 0); return ok; },
    look: (yawRel, pitch = 0) => (__G.marine.aim(__G.war.carrier.yaw + yawRel, pitch), 1),
    door: k => __DOORS.get('ALBATROSS#' + k),
  }, 1)`);
  await h.key('tap', 'KeyY'); await h.wait(500);
  await h.expect("__G.G.craft === 'foot' && __G.foot.exists");
  await h.eval('(() => { const c = __G.war.carrier; c.path = []; c.goal = null; c.speed = 0; c.v.set(0, 0, 0); return !!c.interior; })()');
  await h.expect('!!__G.war.carrier.interior && !!__G.war.carrier.interior.bridge');
  // the angled deck on foot: from the stern, port quarter, looking up the landing area; then from the bow cats aft
  await h.eval('__F.place(-16.5, 8, 40, 0.2)'); await h.wait(600); await h.eval('__F.look(0.2, -0.1)'); await h.wait(900); await h.shot('deck-angled-from-the-stern');
  await h.eval('__F.place(-14.5, 8, -40, Math.PI)'); await h.wait(600); await h.eval('__F.look(Math.PI - 0.35, -0.1)'); await h.wait(900); await h.shot('deck-from-the-bow');
  await h.eval('__F.place(-28, 8, -12, 0.5)'); await h.wait(600); await h.eval('__F.look(0.65, -0.22)'); await h.wait(900); await h.shot('deck-sponson-edge');
  // the bridge: at the helm (where helm.js stands you), looking forward; the lee helm; the port side
  await h.eval('__F.place(-0.2, 17.1, -2.85, 0)'); await h.wait(500); await h.eval('__F.look(0, -0.18)'); await h.wait(1200); await h.shot('bridge-at-the-helm');
  await h.eval('__F.look(-0.5, -0.45)'); await h.wait(900); await h.shot('bridge-lee-helm');
  await h.eval('__F.look(0.9, -0.2)'); await h.wait(900); await h.shot('bridge-port-captains-chair');
  await h.eval('__F.place(0.4, 17.1, 2.4, 0)'); await h.wait(500); await h.eval('__F.look(0.05, -0.12)'); await h.wait(1000); await h.shot('bridge-from-aft');
  await h.eval('__F.look(0, 0.5)'); await h.wait(700); await h.shot('bridge-deckhead');
  await h.eval('__F.place(-1.0, 17.1, -4.9, 0)'); await h.wait(500); await h.eval('__F.look(0.25, -0.62)'); await h.wait(1000); await h.shot('bridge-sill-console');
  // Pri-Fly: on the island top beside the bridge hatch, the door in Pri-Fly's starboard face; in to the boss's chair
  await h.eval('__F.place(1.8, 21.3, 1.975, Math.PI / 2)'); await h.wait(600);
  await h.eval('__F.loc()');
  await h.key('tap', 'KeyF'); await h.waitFor("__F.door('prifly').a > 0.99", 90000);
  await h.shot('prifly-door-open');
  await h.key('down', 'KeyW'); await h.waitFor('__F.loc().tx < 0.3', 40000); await h.key('up', 'KeyW');
  await h.eval('__F.loc()');
  await h.expect('__F.loc().tx < 0.4 && Math.abs(__F.loc().y - 21.3) < 0.15', 'inside Pri-Fly');
  // at the port windows between the boss's and the mini boss's chairs: down on the flight deck, aft to the groove
  await h.eval('__F.place(-2.35, 21.3, 2.55, Math.PI / 2)'); await h.wait(500); await h.eval('__F.look(Math.PI / 2 + 0.15, -0.62)'); await h.wait(1200); await h.shot('prifly-over-the-deck');
  await h.eval('__F.look(Math.PI / 2 + 0.95, -0.45)'); await h.wait(900); await h.shot('prifly-to-the-groove');
  await h.eval('__F.look(Math.PI / 2 - 0.7, -0.4)'); await h.wait(900); await h.shot('prifly-to-the-bow');
  await h.eval('__F.place(-1.0, 21.3, 1.2, Math.PI)'); await h.wait(500); await h.eval('__F.look(Math.PI, -0.1)'); await h.wait(900); await h.shot('prifly-status-board');
  // the hangar deck
  await h.eval('__F.place(-10.5, 4.25, 20, 0)'); await h.wait(600); await h.eval('__F.look(0.1, 0)'); await h.wait(1000); await h.shot('hangar-forward');
  await h.eval('(() => { const r = __G.renderer.info.render; return { calls: r.calls, tris: r.triangles }; })()');
}
