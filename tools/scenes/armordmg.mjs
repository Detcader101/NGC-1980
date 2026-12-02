// Armour component damage in the game (ngc/look-damage): the M60A3 at the home island's motor pool - sabots through
// the running gear (road wheels off, the track thrown), the engine shot up (smoke from the engine deck), a holed fuel
// tank (stains on the ground), an engine fire; and the field repair: everything back, both tracks on.
//   CHROME_PATH=... node snap.mjs scenes/armordmg.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.5');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 120000); await h.wait(800);
  await h.eval(`(() => { const T = __G.m60C, s = __G.GR.motorPool(__G.HOME_B.isl, 4.6); T.spawnAt(s); __G.crafts.control('m60', 0, 'spawn'); return { craft: __G.G.craft }; })()`);
  await h.waitFor("__G.G.craft === 'm60'", 20000); await h.wait(800);
  await h.eval(`(() => { const T = __G.m60C; T.view = 'chase'; T.orbit.yaw = 2.3; T.orbit.pitch = 0.25; return 1; })()`); await h.wait(1500);
  await h.expect('__G.m60C.V.dmgX.status().length === 0', 'clean: no damage words');
  // ---- sabots through the left running gear from the side, until the track comes off
  await h.eval(`(() => { const V = __G.m60C.V; let n = 0; for (let i = 0; i < 40 && !V.fm.dmg.thrown[0]; i++, n++) V.hit({ round: 'M735', range: 600, o: [-6, 0.45, -2 + (i % 5) * 1.0], d: [1, 0, 0] }); return { shots: n, status: V.dmgX.status(), thrown: V.fm.dmg.thrown }; })()`);
  await h.expect('__G.m60C.V.fm.dmg.thrown[0]', 'the left track is off');
  // ---- the engine and a fuel tank: smoke, stains, and a fire
  await h.eval(`(() => { const V = __G.m60C.V, C = id => V.armor.COMPS.find(c => c.id === id); C('engine').hp = 0.25; C('fuelL').hp = 0.1; V.fire.where = 'engine'; V.fire.t = 0; return V.dmgX.status(); })()`);
  await h.wait(3000); await h.shot('m60-thrown-track-engine-fire-chase');
  await h.eval(`(__G.m60C.orbit.yaw = -0.6, __G.m60C.orbit.pitch = 0.5, 1)`); await h.wait(2000); await h.shot('m60-engine-deck-from-behind');
  await h.eval(`(__G.m60C.V.fire.where = null, 1)`); await h.wait(2500); await h.shot('m60-engine-smoke-fuel-stains');
  // ---- the field repair (in the game it runs at a service point - a friendly pad, the carrier - while she stands still)
  await h.eval(`(() => { const V = __G.m60C.V; for (let i = 0; i < 400; i++) V.dmgX.repair(0.1); return { status: V.dmgX.status(), thrown: V.fm.dmg.thrown, worst: Math.min(...V.armor.COMPS.map(c => c.hp)) }; })()`);
  await h.expect('!__G.m60C.V.fm.dmg.thrown[0] && __G.m60C.V.armor.COMPS.every(c => c.hp === 1)', 'repaired: tracks on, every part back');
  await h.wait(1500); await h.shot('m60-repaired');
}
