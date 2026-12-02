// QA TOUR B (ngc/qa-sweep): the land side of the clipping / placement sweep - on foot at the home base first and third
// person (stand, crouch, prone; the M16A1, M203, M60, M72 LAW, M1911), the M60A3 (driver, gunner sight and station,
// commander cupola, loader, head out, exterior), the M113A2 (driver, commander .50, troop bay, exterior), the M151 /
// M35 / Land Rover (driver, gunner, troop seat, exterior), the village street and a house's rooms, WESTGATE AFB, the
// C-130 (cockpit, exterior, the cargo deck with the jumpers on a jump run), an MV-22 with its troopers aboard, the SR-71
// (pilot, RSO, exterior), the cave, under water. Close-ups of wheels, tracks, skids, gear, hatches and seats; the
// clearance probe on every parked craft; the FRONT CHECK at every first-person spot.
//   from tools/:  CHROME_PATH=... SNAP_NAV_MS=120000 node snap.mjs scenes/qa_tour_b.mjs --no-benchmark
//   QA_PART=foot,armor,wheeled,village,westgate,c130,mv22,sr71,cave,water   (any subset, in this order)
import { install, fp, cam, camObj, off, look, unhold, gap, parts } from '../qa-tourkit.mjs';
export default async function (h) {
  const P = parts('foot,armor,wheeled,village,westgate,c130,mv22,sr71,cave,water');
  await h.goto('?debug&auto&kb&peace&res=0.6');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 60000);
  await install(h);
  await h.eval('(__G.G.mat = 1000, 1)');
  const onFoot = async () => { if (await h.eval("__G.G.craft !== 'foot'")) { await h.key('tap', 'KeyY'); await h.waitFor("__G.G.craft === 'foot'", 10000); } await h.eval("(__G.marine.view = 'first', 1)"); };
  const toHeli = async () => { await h.eval('(__G.toHeli(), 1)'); await h.waitFor("__G.G.craft === 'heli'", 20000); await h.wait(600); };
  const third = async (name) => { await h.eval("(__G.marine.view = 'third', 1)"); await h.wait(900); await h.shot(name); await h.eval("(__G.marine.view = 'first', 1)"); };
  // the Huey set down on the home pad: the base is drawn round her and the Marine spawns beside her
  const padHuey = async () => { await toHeli(); await h.eval(`(() => { const p = __G.PAD; __G.H.reset(new __G.THREE.Vector3(p.x, __G.groundY(p.x, p.z) + 2, p.z), 0.3, true, 1); __G.HI.setCollective(0); __G.G.heliColl = 0; return 1; })()`); await h.waitFor('__G.H.landed', 30000); await h.wait(800); };
  const HOVER = (xExpr, zExpr, agl, yaw) => `(() => { const G = __G, x = ${xExpr}, z = ${zExpr}, y = Math.max(G.groundY(x, z), 0) + ${agl}; G.H.reset(new G.THREE.Vector3(x, y, z), ${yaw}, false, 1); G.HI.setCollective(0.45);
    clearInterval(window.__hold); const ty = y; window.__hold = setInterval(() => { const H = G.H; if (!H.pos) return; const err = ty - H.pos.y; G.HI.setCollective(Math.max(0.2, Math.min(0.7, 0.45 + err * 0.02 - H.vel.y * 0.04))); }, 50); return Math.round(y); })()`;
  // the Marine at the base beside the pad, facing the HQ
  const atBase = async () => {
    const S = await h.eval(`(() => { const I = __G.HOME_B.isl, s = I.structs.find(s => s.kind === 'hq'), p = __G.PAD; const x = p.x + 16, z = p.z + 12, y = __G.groundY(x, z); const yaw = s ? Math.atan2(x - s.x, z - s.z) : 0;
      const ok = __G.foot.spawnAt({ x, y: y + 0.3, z, yaw }); __G.crafts.control('foot', 0, 'command'); __G.marine.aim(yaw, 0); window.__FS = { x, z, yaw, ok: !!ok }; return __FS; })()`, 'the base spot');
    await h.expect("__G.G.craft === 'foot' && __G.foot.exists", 'on foot at the home base'); await h.wait(1500); return S;
  };

  // ================================================================== on foot: every weapon, every stance, first and third person
  if (P('foot')) {
    await padHuey(); await atBase();
    // the range loadout: M16A1/M203, M60, M72A2, M1911A1 (the rifleman carries the M16A1, the LAW and the M1911)
    await h.eval(`(() => { const Mr = __G.marine, MS = Mr.MS, I = Mr.I, inv = MS.inv, fresh = I.loadout('range'); for (const k of Object.keys(inv)) delete inv[k]; Object.assign(inv, fresh); I.relink(inv); MS.B.attach(MS.R); return MS.R.slots.map(s => s && (s.key || s.name || s.id || s)); })()`, 'range loadout');
    await h.wait(1500);
    const FOOT = '(() => { const W = __G.foot.W, S = __G.marine.S; return { x: W.x, y: W.y, z: W.z, yaw: S.yaw }; })';
    const press = a => h.eval(`(__G.marine.press('${a}'), 1)`);
    const stance = async st => { await press('stance:' + st); await h.wait(2800); await h.eval('__G.marine.S.stance', 'stance'); };
    const adsOn = () => h.eval('(__G.marine.input({ ads: true }), 1)'), adsOff = () => h.eval('(__G.marine.input({ ads: false }), 1)');
    const fpv = async (tag, { down = true } = {}) => {
      await h.eval("(__G.marine.view = 'first', __G.marine.aim(__FS.yaw, 0), 1)"); await fp(h, `fp-${tag}`);
      if (down) { await h.eval('(__G.marine.aim(__FS.yaw, -1.25), 1)'); await h.wait(700); await h.shot(`fp-${tag}-look-down`); await h.eval('(__G.marine.aim(__FS.yaw, 0), 1)'); }
    };
    const tpv = async tag => {   // third person: the chase camera, then close-ups from the front, the side and low at the feet (the body is drawn in third person only)
      await h.eval("(__G.marine.view = 'third', 1)"); await h.wait(900); await h.shot(`tp-${tag}`);
      await cam(h, `tp-${tag}-front-close`, FOOT, [0, 1.2, -2.6], [0, 0.9, 0], 900);
      await cam(h, `tp-${tag}-side-close`, FOOT, [2.4, 1.0, 0.2], [0, 0.8, 0], 900);
      await cam(h, `tp-${tag}-low-feet`, FOOT, [1.6, 0.3, -1.6], [0, 0.15, 0], 900);
      await off(h); await h.eval("(__G.marine.view = 'first', 1)"); await h.wait(300);
    };
    await fpv('m16-stand'); await tpv('m16-stand');
    await adsOn(); await h.wait(1200); await fpv('m16-stand-ads', { down: false }); await tpv('m16-stand-ads'); await adsOff();
    await stance('crouch'); await fpv('m16-crouch'); await tpv('m16-crouch'); await adsOn(); await h.wait(1000); await fpv('m16-crouch-ads', { down: false }); await tpv('m16-crouch-ads'); await adsOff();
    await stance('prone'); await fpv('m16-prone'); await tpv('m16-prone'); await adsOn(); await h.wait(1000); await fpv('m16-prone-ads', { down: false }); await tpv('m16-prone-ads'); await adsOff();
    await stance('stand');
    await press('gl'); await h.wait(1500); await fpv('m203-stand'); await tpv('m203-stand'); await adsOn(); await h.wait(1000); await fpv('m203-stand-ads', { down: false }); await adsOff(); await press('gl'); await h.wait(1200);
    await press('slot2'); await h.wait(3500); await fpv('m60-stand'); await tpv('m60-stand'); await adsOn(); await h.wait(1200); await fpv('m60-stand-ads', { down: false }); await tpv('m60-stand-ads'); await adsOff();
    await stance('crouch'); await fpv('m60-crouch'); await tpv('m60-crouch');
    await stance('prone'); await h.eval('(__G.marine.input({ bipod: true }), 1)'); await h.wait(1200); await fpv('m60-prone'); await tpv('m60-prone'); await adsOn(); await h.wait(1000); await fpv('m60-prone-ads', { down: false }); await tpv('m60-prone-ads'); await adsOff(); await stance('stand');
    await press('slot3'); await h.wait(3000); await fpv('law-closed'); await tpv('law-closed');
    await press('law'); await h.wait(3500); await fpv('law-extended'); await tpv('law-extended'); await adsOn(); await h.wait(1000); await fpv('law-extended-ads', { down: false }); await tpv('law-extended-ads'); await adsOff();
    await stance('crouch'); await fpv('law-crouch'); await tpv('law-crouch'); await stance('prone'); await fpv('law-prone'); await tpv('law-prone'); await stance('stand');
    await press('slot4'); await h.wait(2500); await fpv('m1911-stand'); await tpv('m1911-stand'); await adsOn(); await h.wait(1000); await fpv('m1911-stand-ads', { down: false }); await tpv('m1911-stand-ads'); await adsOff();
    await stance('crouch'); await fpv('m1911-crouch'); await tpv('m1911-crouch'); await stance('prone'); await fpv('m1911-prone'); await tpv('m1911-prone'); await stance('stand');
    await press('slot1'); await h.wait(2500);
    await h.key('down', 'KeyW'); await h.wait(1500); await h.eval("(__G.marine.view = 'third', 1)"); await h.wait(600); await h.shot('tp-m16-walking'); await h.key('up', 'KeyW'); await h.wait(300);
    await h.key('down', 'ShiftLeft'); await h.key('down', 'KeyW'); await h.wait(1500); await h.shot('tp-m16-sprinting'); await h.key('up', 'KeyW'); await h.key('up', 'ShiftLeft'); await h.eval("(__G.marine.view = 'first', 1)");
  }

  // ================================================================== armour: the M60A3 and the M113A2 at the home motor pool
  if (P('armor')) {
    if (await h.eval("__G.G.craft === 'heli'")) await padHuey();
    await h.eval('(__G.m60C.spawnAt({ ...__G.GR.motorPool(__G.HOME_B.isl, 4.6), state: "hot" }), __G.crafts.control("m60", 0, "swap"), 1)'); await h.wait(2500);
    await h.expect('__G.G.craft === "m60" && __G.m60C.firstPerson()', 'in the M60A3 driver seat');
    const M = '__G.m60C', MG = '__Q.find(/m60/i, __G.m60C.frame({}))';
    const seat = async i => { await h.eval(`(${M}.setSeat(${i}), 1)`); await h.wait(700); };
    const hatch = async (k, open) => { await h.eval(`(${M}.hatchWant.${k} = ${open ? 1 : 0}, 1)`); await h.waitFor(`${M}.hatch.${k} ${open ? '> 0.85' : '< 0.15'}`, 60000); await h.wait(400); };
    await look(h, 0, 0, 800); await fp(h, 'm60-driver-ahead');
    for (const [n, y, p] of [['panel', 0.75, -0.45], ['tbar', 0, -0.75], ['right-rack', -1.0, -0.4], ['left', 1.0, -0.3], ['up', 0, 0.6], ['back', 3.0, -0.2]]) { await look(h, y, p); await h.shot('m60-driver-' + n); }
    await hatch('driver', true); await look(h, 0, -0.05, 800); await fp(h, 'm60-driver-head-out');
    for (const [n, y, p] of [['left', 1.4, -0.2], ['right', -1.4, -0.2], ['back', 3.0, -0.3], ['down', 0, -0.9]]) { await look(h, y, p); await h.shot('m60-driver-head-out-' + n); }
    await hatch('driver', false);
    await seat(1); await look(h, 0, 0, 800); await h.shot('m60-gunner-sight');
    await h.eval(`(${M}.station = true, 1)`); await look(h, 0, 0, 800); await fp(h, 'm60-gunner-station');
    for (const [n, y, p] of [['left', 0.6, -0.2], ['right', -0.9, -0.1], ['up', 0, 0.6], ['down', 0, -0.9], ['back', 2.8, -0.2]]) { await look(h, y, p); await h.shot('m60-gunner-station-' + n); }
    await h.eval(`(${M}.station = false, 1)`);
    await seat(2); await look(h, 0, -0.1, 800); await fp(h, 'm60-commander-cupola');
    for (const [n, y, p] of [['left', 1.2, -0.15], ['right', -1.2, -0.15], ['down', 0, -0.9], ['back', 3.0, -0.1], ['up', 0, 0.7]]) { await look(h, y, p); await h.shot('m60-commander-' + n); }
    await hatch('cupola', true); await look(h, 0, 0, 800); await fp(h, 'm60-commander-head-out');
    for (const [n, y, p] of [['left', 1.5, -0.1], ['right', -1.5, -0.1], ['back', 3.1, -0.2], ['down-at-the-turret', 0, -0.8]]) { await look(h, y, p); await h.shot('m60-commander-head-out-' + n); }
    await hatch('cupola', false);
    await seat(3); await look(h, 0, 0, 800); await fp(h, 'm60-loader'); await look(h, -1.2, -0.3); await h.shot('m60-loader-breech'); await look(h, 1.2, -0.2); await h.shot('m60-loader-left'); await look(h, 0, -0.9); await h.shot('m60-loader-down');
    await hatch('loader', true); await look(h, 0, 0, 800); await fp(h, 'm60-loader-head-out'); await look(h, -1.0, -0.3); await h.shot('m60-loader-head-out-right'); await hatch('loader', false);
    await seat(0); await unhold(h);
    await h.eval(`(${M}.view = 'chase', 1)`); await h.wait(1200); await h.shot('m60-chase');
    for (const [n, p, t] of [['front-quarter', [7, 2.5, -9], [0, 1.2, 0]], ['side', [9, 1.5, 0], [0, 1.2, 0]], ['rear', [-6, 2.5, 8], [0, 1.5, 0]], ['tracks-close', [3.2, 0.5, -3], [1.2, 0.3, 0]], ['tracks-rear-close', [-3.2, 0.5, 3], [-1.2, 0.3, 0]], ['gun-mantlet-close', [2, 2.6, -7], [0, 2.3, -2]], ['cupola-close', [2.5, 3.6, 2.5], [0.6, 3.0, 0.8]], ['turret-roof-above', [0, 7, -1], [0, 3, 0]], ['underside-low', [6, 0.15, -2], [0, 0.4, 0]]]) await cam(h, 'm60-ext-' + n, M, p, t);
    await gap(h, 'the M60A3 at the motor pool', MG);
    await off(h);
    await hatch('cupola', true); await hatch('loader', true); await hatch('driver', true);
    await cam(h, 'm60-ext-hatches-open-crew', M, [5, 3.5, -4], [0, 2.8, 0.5]); await cam(h, 'm60-ext-hatches-open-close', M, [2.2, 3.8, 1.5], [0.3, 3.1, 0.6]); await cam(h, 'm60-ext-driver-hatch-open-close', M, [-2.5, 2.2, -5], [-0.6, 1.4, -2.6]); await off(h);
    await hatch('cupola', false); await hatch('loader', false); await hatch('driver', false);
    await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
    await h.eval("(__G.marine.view = 'first', 1)"); await fp(h, 'fp-m60-from-outside'); await third('tp-m60-from-outside');
    // the M113A2
    await h.eval('(__G.m113C.spawnAt({ ...__G.GR.motorPool(__G.HOME_B.isl, 3), state: "hot" }), __G.crafts.control("m113", 0, "swap"), 1)'); await h.wait(2500);
    await h.expect('__G.G.craft === "m113" && __G.m113C.firstPerson()', 'in the M113A2 driver seat');
    const X = '__G.m113C', XG = '__Q.find(/m113/i, __G.m113C.frame({}))';
    const xseat = async i => { await h.eval(`(${X}.setSeat(${i}), 1)`); await h.wait(700); };
    const xhatch = async (k, open) => { await h.eval(`(${X}.hatchWant.${k} = ${open ? 1 : 0}, 1)`); await h.waitFor(`${X}.hatch.${k} ${open ? '> 0.85' : '< 0.15'}`, 60000); await h.wait(400); };
    await look(h, 0, 0, 800); await fp(h, 'm113-driver-ahead');
    for (const [n, y, p] of [['panel', 0.6, -0.5], ['left', 1.2, -0.2], ['right', -1.2, -0.2], ['back', 3.0, -0.2], ['down', 0, -0.9]]) { await look(h, y, p); await h.shot('m113-driver-' + n); }
    await xhatch('driver', true); await look(h, 0, 0, 800); await fp(h, 'm113-driver-head-out'); for (const [n, y, p] of [['left', 1.4, -0.2], ['right', -1.4, -0.2], ['back', 3.0, -0.3]]) { await look(h, y, p); await h.shot('m113-driver-head-out-' + n); } await xhatch('driver', false);
    await xseat(1); await look(h, 0, -0.1, 800); await fp(h, 'm113-commander-cupola'); await look(h, 1.2, -0.15); await h.shot('m113-commander-left'); await look(h, -1.2, -0.15); await h.shot('m113-commander-right'); await look(h, 0, -0.9); await h.shot('m113-commander-down');
    await xhatch('cupola', true); await look(h, 0, 0, 800); await fp(h, 'm113-commander-head-out-50cal'); for (const [n, y, p] of [['left', 1.5, -0.1], ['right', -1.5, -0.1], ['back', 3.1, -0.2], ['down-at-the-gun', 0, -0.7]]) { await look(h, y, p); await h.shot('m113-commander-head-out-' + n); } await xhatch('cupola', false);
    await xseat(2); await look(h, 0, 0, 800); await fp(h, 'm113-troop-bay-forward', { clear: false });
    for (const [n, y, p] of [['aft-ramp', 3.14, -0.1], ['across', 1.57, -0.2], ['across-other', -1.57, -0.2], ['floor', 0, -1.0], ['roof', 0, 0.8]]) { await look(h, y, p); await h.shot('m113-troop-bay-' + n); }
    await xhatch('cargo', true); await look(h, 0, 0, 800); await fp(h, 'm113-troop-bay-hatch-open-standing', { clear: false }); await look(h, 1.5, -0.1); await h.shot('m113-troop-bay-hatch-open-left'); await look(h, 3.1, -0.3); await h.shot('m113-troop-bay-hatch-open-back'); await xhatch('cargo', false);
    await xseat(0); await unhold(h);
    await h.eval(`(${X}.view = 'chase', 1)`); await h.wait(1200); await h.shot('m113-chase');
    for (const [n, p, t] of [['front-quarter', [6, 2.2, -7], [0, 1, 0]], ['side', [7, 1.3, 0], [0, 1, 0]], ['rear-ramp', [-4, 2, 6], [0, 1, 2.5]], ['tracks-close', [2.8, 0.5, -2.5], [1.0, 0.3, 0]], ['bow-trim-vane-close', [0, 1.5, -6], [0, 0.8, -2.4]], ['cupola-close', [2, 3, 0], [0.5, 2.4, -0.4]], ['underside-low', [5, 0.15, -1], [0, 0.4, 0]]]) await cam(h, 'm113-ext-' + n, X, p, t);
    await gap(h, 'the M113A2 at the motor pool', XG);
    await off(h);
    await xhatch('cupola', true); await xhatch('cargo', true); await xhatch('driver', true); await cam(h, 'm113-ext-hatches-open', X, [4, 3.2, -4], [0, 2.3, 0]); await cam(h, 'm113-ext-cargo-hatch-open-close', X, [-2.5, 3.2, 3], [0, 2.3, 0.5]); await off(h); await xhatch('cupola', false); await xhatch('cargo', false); await xhatch('driver', false);
    await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
    await h.eval("(__G.marine.view = 'first', 1)"); await fp(h, 'fp-m113-from-outside'); await third('tp-m113-from-outside');
  }

  // ================================================================== wheels: the M151A2, the M35A2, the Land Rover
  if (P('wheeled')) {
    if (await h.eval("__G.G.craft === 'heli'")) await padHuey();
    for (const [id, hi, gunner, troop] of [['m151', 1.2, 2, null], ['m35', 2.2, 2, 3], ['landrover', 1.3, null, null]]) {
      const ok = await h.eval(`(() => { const V = __G.pool.spawners['${id}'](__G.HOME_B.isl, { running: true, owner: 'player' }); if (!V) return 0; window.__W = V; return __G.crafts.control(V.id, 0, 'swap'); })()`, id);
      if (!ok) { await h.log(`${id}: no room / no craft`); continue; }
      await h.wait(1800); await h.eval(`(__W.view = 'first', 1)`);
      await look(h, 0, 0, 800); await fp(h, `${id}-driver-ahead`);
      for (const [n, y, p] of [['panel', 0.12, -0.42], ['levers', -0.35, -0.85], ['left', 0.9, -0.15], ['right', -0.9, -0.15], ['left-far', 1.4, -0.1], ['right-far', -1.4, -0.1], ['lap', 0, -1.1], ['behind', 3.0, -0.1], ['up', 0, 0.7]]) { await look(h, y, p); await h.shot(`${id}-driver-${n}`); }
      const toSeat = async k => { await h.eval(`(__G.crafts.control(__W.id, ${k}, 'swap'), 1)`); await h.wait(700); await h.eval('({ seat: __W.seat, reg: __G.crafts.seat })', 'seat'); };
      if (gunner !== null) { await toSeat(gunner); await look(h, 0, 0, 800); await fp(h, `${id}-gunner`); await look(h, 1.0, 0); await h.shot(`${id}-gunner-left`); await look(h, -1.0, 0); await h.shot(`${id}-gunner-right`); await look(h, 0, -0.8); await h.shot(`${id}-gunner-down`); await look(h, 3.0, -0.2); await h.shot(`${id}-gunner-back`); }
      if (troop !== null) { await toSeat(troop); await look(h, 0, 0, 800); await fp(h, `${id}-troop-seat`, { clear: false }); await look(h, -1.57, -0.2); await h.shot(`${id}-troop-seat-across`); await look(h, 1.57, -0.2); await h.shot(`${id}-troop-seat-forward`); await look(h, 0, -1.0); await h.shot(`${id}-troop-seat-floor`); }
      await toSeat(0); await unhold(h);
      await h.eval(`(__W.view = 'chase', 1)`); await h.wait(1200); await h.shot(`${id}-chase`);
      for (const [n, p, t] of [['front-quarter', [4, hi, -5], [0, 0.7, 0]], ['side', [5, 0.9, 0], [0, 0.7, 0]], ['rear', [-3, hi, 5], [0, 0.8, 0]], ['wheels-close', [2.6, 0.5, -2.2], [0, 0.35, 0.3]], ['rear-wheels-close', [-2.6, 0.5, 2.2], [0, 0.35, 0]], ['cab-close', [2.2, hi + 0.3, -1.5], [0, hi - 0.2, 0]], ['underside-low', [4, 0.1, -1], [0, 0.3, 0]], ['from-above', [0, 6, -2], [0, 0.8, 0]]]) await cam(h, `${id}-ext-${n}`, '__W', p, t);
      await gap(h, `the ${id} at the motor pool`, '__W.model.group');
      await off(h);
      await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
      await h.eval("(__G.marine.view = 'first', 1)"); await fp(h, `fp-${id}-from-outside`); await third(`tp-${id}-from-outside`);
    }
  }

  // ================================================================== the village: the street, a facade, a house's rooms, the Huey over it
  if (P('village')) {
    await onFoot();
    const D = await h.eval(`(() => { const e = __WORLD.zone.find(e => e.I.name === 'HOME ISLAND'); const bld = e.items.filter(i => i.t === 'house' || i.t === 'terrace' || i.t === 'cottage');
      const cx = bld.reduce((s, b) => s + b.x, 0) / bld.length, cz = bld.reduce((s, b) => s + b.z, 0) / bld.length;
      const it = bld.filter(b => b.t !== 'cottage').sort((a, b) => Math.hypot(a.x - cx, a.z - cz) - Math.hypot(b.x - cx, b.z - cz))[0];
      const c = Math.cos(it.yaw), s = Math.sin(it.yaw), v = it.d / 2 + 1.6; window.__V = { x: it.x, z: it.z, y: it.y, yaw: it.yaw, t: it.t, fx: s, fz: c, dx: it.x + s * v, dz: it.z + c * v, cx, cz, n: bld.length }; return __V; })()`, 'the village');
    const foot = (x, y, z, yaw, pitch = 0) => h.eval(`(() => { const ok = __G.foot.spawnAt({ x: ${x}, y: ${y}, z: ${z}, yaw: ${yaw} }); __G.crafts.control('foot', 0, 'command'); __G.marine.aim(${yaw}, ${pitch}); return ok; })()`);
    await foot(D.dx + D.fx * 7, D.y + 0.3, D.dz + D.fz * 7, D.yaw); await h.wait(4000);
    await fp(h, 'village-facade-foot'); await third('tp-village-facade');
    await h.eval(`(__G.marine.aim(__V.yaw + Math.PI / 2, 0.02), 1)`); await h.wait(700); await h.shot('village-street-foot'); await third('tp-village-street');
    await h.eval(`(__G.marine.aim(__V.yaw + Math.PI / 2, -1.1), 1)`); await h.wait(700); await h.shot('village-street-kerb-look-down');
    await foot(D.dx + D.fx * 2.6, D.y + 0.3, D.dz + D.fz * 2.6, D.yaw, 0.12); await h.wait(700); await fp(h, 'village-door-close');
    const VF = `({ x: ${D.dx}, y: ${D.y}, z: ${D.dz}, yaw: ${D.yaw} })`;
    await cam(h, 'village-street-kerb-low', VF, [0, 0.4, 3], [0, 0.5, -25]);
    await cam(h, 'village-street-kerb-low-other-way', VF, [0, 0.4, -3], [0, 0.5, 25]);
    await cam(h, 'village-facade-foot-of-the-wall', VF, [2.5, 0.3, -1.5], [0, 0.2, -1.6]);
    await cam(h, 'village-roofs-above', VF, [0, 12, 12], [0, 3, -10]);
    await cam(h, 'village-overhead', VF, [0, 60, 0], [0, 0, -1]);
    await off(h);
    // into a house: the front door (shut, open), the hall, the living room, looking back, the floor and the ceiling
    const ok = await h.eval(`(() => { const p = __V, R = __SOLID.roomsNear(p.cx, p.cz, 700).filter(r => r.it.t === 'house' && r.it.floors === 2).sort((a, b) => Math.hypot(a.it.x - p.cx, a.it.z - p.cz) - Math.hypot(b.it.x - p.cx, b.it.z - p.cz))[0]; if (!R) return null;
      const it = R.it, d = R.P.doors.find(d => d.out), c = Math.cos(it.yaw), s = Math.sin(it.yaw), v = d.v + 1.6;
      window.__H = { it, d, key: R.P.key + '#' + d.id, out: () => { const W = __G.foot.W, dx = W.x - it.x, dz = W.z - it.z; return +(s * dx + c * dz).toFixed(2); } };
      __G.foot.spawnAt({ x: it.x + c * d.u + s * v, y: it.y + 0.3, z: it.z - s * d.u + c * v, yaw: it.yaw }); __G.marine.aim(it.yaw, 0); return { t: it.t, x: it.x, z: it.z, door: d.u }; })()`, 'a two-storey house');
    if (ok) {
      await h.wait(1500); await fp(h, 'house-front-door-shut');
      await h.key('tap', 'KeyF'); await h.waitFor("__DOORS.get(__H.key).a > 0.99", 90000); await h.wait(600);
      await fp(h, 'house-door-open-from-outside');
      await h.key('down', 'KeyW'); await h.waitFor('__H.out() < __H.d.v - 1.2', 90000); await h.key('up', 'KeyW');
      await h.expect('__H.out() < __H.d.v - 1', 'in the hall');
      await h.eval('(__G.marine.aim(__H.it.yaw, -0.1), 1)'); await fp(h, 'house-hall');
      await h.eval('(__G.marine.aim(__H.it.yaw + 0.9, -0.15), 1)'); await h.wait(900); await h.shot('house-living-room');
      await h.eval('(__G.marine.aim(__H.it.yaw - 0.9, -0.15), 1)'); await h.wait(900); await h.shot('house-other-room');
      await h.eval('(__G.marine.aim(__H.it.yaw - 2.4, -0.1), 1)'); await h.wait(900); await h.shot('house-inside-looking-back');
      await h.eval('(__G.marine.aim(__H.it.yaw, -1.2), 1)'); await h.wait(700); await h.shot('house-floor');
      await h.eval('(__G.marine.aim(__H.it.yaw, 0.9), 1)'); await h.wait(700); await h.shot('house-ceiling');
      await third('tp-house-hall');
      await h.key('down', 'KeyW'); await h.wait(2500); await h.key('up', 'KeyW'); await h.eval('(__G.marine.aim(__H.it.yaw + 0.5, -0.1), 1)'); await h.wait(800); await fp(h, 'house-back-room');
      await h.eval('(__G.marine.aim(__H.it.yaw - 2.4, -0.05), 1)'); await h.wait(700); await h.shot('house-back-room-looking-to-the-door');
    }
    // the Huey over the village: the chase camera at 60 m, the cockpit
    await toHeli();
    const face = (x, z, tx, tz) => Math.atan2(-(tx - x), -(tz - z));
    await h.eval(HOVER(`${D.cx + 60}`, `${D.cz + 70}`, 60, face(D.cx + 60, D.cz + 70, D.cx, D.cz))); await h.wait(3000);
    await h.eval('(__G.cockpitCam = false, 1)'); await h.wait(800); await h.shot('huey-chase-60m-village');
    await h.eval('(__G.cockpitCam = true, 1)'); await look(h, 0.3, -0.5, 900); await h.shot('huey-cockpit-over-village'); await unhold(h); await h.eval('(__G.cockpitCam = false, 1)');
    await h.eval('(clearInterval(window.__hold), 1)');
  }

  // ================================================================== WESTGATE AFB on foot and from the ground, the hangar and the shelter
  if (P('westgate')) {
    await toHeli();
    await h.eval(HOVER('__AIRBASE.AIRBASE.toW(-400, 500)[0]', '__AIRBASE.AIRBASE.toW(-400, 500)[1]', 150, 0)); await h.wait(3000);
    const W = async (name, u, v, tu, tv, pitch = 0.05, tp = false) => {
      const Q = await h.eval(`(() => { const L = __AIRBASE.AIRBASE, p = L.toW(${u}, ${v}), t = L.toW(${tu}, ${tv}); return { x: p[0], z: p[1], y: L.E, tx: t[0], tz: t[1] }; })()`);
      const yaw = Math.atan2(Q.x - Q.tx, Q.z - Q.tz);
      await h.eval(`(() => { const ok = __G.foot.spawnAt({ x: ${Q.x}, y: ${Q.y} + 0.3, z: ${Q.z}, yaw: ${yaw} }); __G.crafts.control('foot', 0, 'command'); __G.marine.aim(${yaw}, ${pitch}); return ok; })()`);
      await h.wait(name === 'westgate-tower' ? 5000 : 1500); await fp(h, name); if (tp) await third('tp-' + name);
    };
    await W('westgate-tower', -170, 500, -170, 538, 0.18, true);
    await W('westgate-tower-base-close', -170, 525, -170, 538, 0.3);
    await W('westgate-hangar', -700, 470, -700, 562, 0.1, true);
    await W('westgate-hangar-door-close', -700, 540, -700, 562, 0.15);
    await W('westgate-fire-revetments', 95, 508, 40, 548, 0.05);
    await W('westgate-revetment-close', 140, 516, 140, 535, 0.05);
    await W('westgate-gate', -150, 690, -150, 712, 0.04, true);
    await W('westgate-ramp-edge', -500, 455, -600, 455, 0.0);
    await W('westgate-runway-edge', -300, 40, 300, 0, 0.0);
    const G2 = (name, u, v, y, lu, lv, ly) => h.eval(`(() => { const L = __AIRBASE.AIRBASE, p = L.toW(${u}, ${v}), q = L.toW(${lu}, ${lv}); __Q.cam({ x: 0, y: 0, z: 0, yaw: 0 }, [p[0], L.E + ${y}, p[1]], [q[0], L.E + ${ly}, q[1]]); return 1; })()`).then(() => h.wait(1500)).then(() => h.shot(name));
    await G2('westgate-ramp-ground', -640, 470, 1.8, -737, 560, 6);
    await G2('westgate-hangar-row', -560, 420, 3, -560, 560, 8);
    await G2('westgate-tower-firestation', -60, 470, 2, -150, 545, 14);
    await G2('westgate-runway-threshold', -1949, 0, 4, 0, 0, 0);
    await G2('westgate-runway-surface-low', -900, 2, 0.6, -600, 0, 0.5);
    await G2('westgate-air-300m', 1400, -900, 300, -400, 300, 0);
    // the C-130 in its hangar and the SR-71 in its shelter (parked for the picture)
    await h.eval(`(() => { const L = __AIRBASE.AIRBASE; __AIRBASE.c130C.parkAt(L.spot('c130', 'park')); __G.sr71C.parkAt(L.spot('sr71', 'park')); return 1; })()`); await h.wait(1500);
    await G2('westgate-c130-in-hangar', -700, 470, 8, -737, 545, 5);
    await G2('westgate-hangar-inside', -690, 524, 4, -745, 548, 5);
    await G2('westgate-c130-in-hangar-wheels-close', -725, 530, 1.2, -737, 545, 1.0);
    await h.eval(`(() => { const L = __AIRBASE.AIRBASE, s = L.spot('sr71', 'park'); window.__SR = { x: s.x, z: s.z, yaw: s.yaw || 0, E: L.E }; return __SR; })()`, 'the SR-71 shelter spot');
    await cam(h, 'westgate-sr71-shelter', '({ x: __SR.x, y: __SR.E, z: __SR.z, yaw: __SR.yaw })', [25, 6, -30], [0, 2, 0]);
    await cam(h, 'westgate-sr71-shelter-close', '({ x: __SR.x, y: __SR.E, z: __SR.z, yaw: __SR.yaw })', [8, 2.5, -18], [0, 1.5, -8]);
    await off(h); await h.eval('(clearInterval(window.__hold), 1)');
  }

  // ================================================================== the C-130H: cockpit and exterior on the ramp; the cargo deck with the jumpers on a jump run
  if (P('c130')) {
    await toHeli();
    const C = '__AIRBASE.c130C';
    await h.eval('(__G.G.mat = 1000, __G.fleet.take("c130"), __AIRBASE.baseOps.deploy("c130", "ramp"), 1)');
    if (await h.waitFor('__G.G.craft === "c130"', 30000)) {
      await h.wait(3000);
      await h.eval(`(${C}.view = 'cockpit', ${C}.lookAt(0, 0), 1)`); await fp(h, 'c130-cockpit-ahead');
      for (const [n, y, p] of [['panel', -0.25, -0.38], ['pedestal', -0.55, -0.75], ['overhead', -0.35, 0.85], ['left-shelf', 0.75, -0.7], ['left-window', 1.4, -0.05], ['copilot', -1.05, -0.15], ['back-right-navigator', -2.4, -0.3], ['back-left-galley', 2.4, -0.35], ['lap', 0, -1.1]]) { await h.eval(`(${C}.lookAt(${y}, ${p}), 1)`); await h.wait(700); await h.shot('c130-cockpit-' + n); }
      await h.eval(`(${C}.view = 'chase', ${C}.orbitTo(2.4, 0.15, 60), 1)`); await h.wait(1500); await h.shot('c130-chase-on-the-ramp');
      for (const [n, p, t] of [['front-quarter', [20, 4, -28], [0, 0, 0]], ['side', [30, 2, 0], [0, 0, 0]], ['rear-ramp', [-10, 3, 25], [0, -1, 12]], ['nose-gear-close', [-3.5, -1.2, -14], [0, -2.6, -11]], ['main-gear-close', [5, -1.2, 0], [2.2, -2.6, 1]], ['prop-close', [8, 0.5, -8], [4.5, 0, -4]], ['flight-deck-windows-close', [4, 1.5, -14], [0, 1.2, -10]], ['underside-low', [12, -2.2, -4], [0, -1.5, 0]]]) await cam(h, 'c130-ext-' + n, C, p, t);
      await gap(h, 'the C-130 on the ramp', `${C}.model.group`);
      await off(h);
      await h.key('tap', 'KeyY'); await h.waitFor('__G.G.craft === "foot"', 10000); await h.wait(800);
      await h.eval("(__G.marine.view = 'first', 1)"); await fp(h, 'fp-c130-from-the-ramp'); await third('tp-c130-from-the-ramp');
    }
    // the jump run: the repair-team drop ordered on the radio at WELLSPRING (c130jump.json), the player a jumper on the cargo deck
    await toHeli();
    await h.eval("(() => { const I = __G.ISLANDS.find(i => i.name === 'WELLSPRING') || __G.ISLANDS.find(i => !i.cave && i.owner === 1 && i !== __G.HOME_B.isl) || __G.ISLANDS[1]; let best = null; for (let a = 0; a < 6.28; a += 0.3) for (let r = 8; r < 60; r += 4) { const x = I.x + Math.cos(a) * r, z = I.z + Math.sin(a) * r, hh = __G.terrainH(x, z); if (hh > 2 && Math.hypot(x - I.pad.x, z - I.pad.z) > 18 && (!best || Math.abs(hh - I.pad.h) < Math.abs(best.h - I.pad.h))) best = { x, z, h: hh }; } __G.H.reset(new __G.THREE.Vector3(best.x, best.h + 1.2, best.z), 0, true, 0); __G.D.hp.rotor = 0.3; __G.G.fuel = 8; window.__b = best; return { I: I.name, best }; })()", 'the drop spot');
    await h.wait(1500);
    await h.eval("(__radioCommands.open('orders'), document.querySelector('#radioCommand [data-repair-drop]').click(), 1)"); await h.wait(500);
    await h.eval("(document.querySelector('#radioCommand [data-correct=\"control:supply\"]').click(), __radioCommands.close(), 1)");
    if (await h.waitFor('!!__G.drop.state', 20000)) {
      await h.waitFor('__G.drop.state.jm.stage >= 4', 600000);
      await look(h, 1.05, -0.2, 1500); await h.shot('c130-cargo-deck-checklist');
      await look(h, 0, 0, 800); await fp(h, 'c130-cargo-deck-ahead', { clear: false });
      for (const [n, y, p] of [['aft', 3.0, -0.1], ['floor', 0, -1.1], ['roof', 0, 0.8], ['across', -1.57, -0.2]]) { await look(h, y, p); await h.shot('c130-cargo-deck-' + n); }
      await unhold(h);
      await h.eval('(__G.drop.toggleView(), 1)'); await h.wait(1200); await h.shot('c130-jump-run-chase'); await h.eval('(__G.drop.toggleView(), 1)');
      await h.waitFor('__G.drop.state.jm.stage >= 7', 600000); await h.wait(800);
      const dl = async (name, p, l) => { await h.eval(`(__G.drop.camLocal = [${JSON.stringify(p)}, ${JSON.stringify(l)}], 1)`); await h.wait(1000); await h.shot(name); };
      await dl('c130-jumpmaster-door-check', [-7, 0.6, 3.5], [-1.9, 0.2, 6.9]);
      await dl('c130-cargo-deck-from-the-ramp', [0, 1.2, 12.5], [0, -0.4, 6.0]);
      await dl('c130-cargo-deck-seated-jumpers-close', [0.9, 0.6, 2], [-1.2, 0.1, 3]);
      await dl('c130-cargo-deck-forward-from-aft', [0, 0.4, 8], [0, 0.2, -4]);
      await dl('c130-cargo-deck-feet-on-the-floor', [0.6, 0.0, 1], [-1.1, -0.6, 3.5]);
      await h.eval('(__G.drop.camLocal = null, 1)');
      await look(h, 0, 0, 800); await fp(h, 'c130-cargo-deck-doors-open', { clear: false }); await look(h, -1.2, -0.1); await h.shot('c130-cargo-deck-doors-open-side'); await unhold(h);
      if (await h.waitFor('__G.drop.state.bundleOut', 600000)) { await h.wait(600); await h.shot('c130-bundle-away'); await dl('c130-stick-in-the-door', [-7, 0.6, 3.5], [-1.9, 0.2, 6.9]); await h.eval('(__G.drop.camLocal = null, 1)'); }
      if (await h.waitFor('__G.drop.state.left === 0', 300000)) { await h.wait(800); await h.shot('c130-static-lines-and-bags'); }
    }
  }

  // ================================================================== an MV-22 with its twelve troopers aboard (an AI unit off the KRAKEN)
  if (P('mv22')) {
    await toHeli();
    await h.eval(HOVER('__G.war.enemyCarrier.p.x + 120', '__G.war.enemyCarrier.p.z + 120', 70, 0)); await h.wait(1500);
    await h.eval(`(() => { const W = __G.war, I = __G.ISLANDS.find(i => i.name === 'SANDBAR') || __G.ISLANDS.find(i => !i.cave && i.owner !== 1) || __G.ISLANDS[2]; const u = W.rotary.make('transport', 2, 0, 0, 0, { target: I }); W.units.push(u); window.__u = u; return { kind: u.kind, phase: u.rot.AI.phase, p: u.p.toArray().map(Math.round) }; })()`, 'the Osprey');
    await h.wait(2500);
    await h.expect('__u.kind === "mv22"', 'an MV-22 on the KRAKEN');
    await camObj(h, 'mv22-cabin-from-the-ramp', '__u.rot.model.group', [0, -0.4, 4.5], [0, -0.9, -3.5]);
    await camObj(h, 'mv22-cabin-rack-close', '__u.rot.model.group', [0.1, -0.5, -1.5], [-0.78, -0.9, -2.6]);
    await camObj(h, 'mv22-cabin-forward', '__u.rot.model.group', [0, -0.4, -3.5], [0, -0.9, 4]);
    await camObj(h, 'mv22-cabin-feet', '__u.rot.model.group', [0.2, -1.0, 0.5], [-0.78, -1.3, -1.5]);
    for (const [n, p, t] of [['front-quarter', [12, 3, -16], [0, 0, 0]], ['side', [18, 2, 0], [0, 0.5, 0]], ['rear-ramp', [-6, 2, 16], [0, -0.5, 5]], ['nacelle-close', [8, 3, -2], [5, 2.5, -1]], ['gear-close', [4, -1.5, -6], [1, -2.8, -5]], ['on-the-deck-low', [10, -2, -8], [0, -1.5, 0]]]) await cam(h, 'mv22-ext-' + n, '__u', p, t);
    await gap(h, 'the MV-22 on the KRAKEN', '__u.rot.model.group');
    await off(h); await h.eval('(clearInterval(window.__hold), 1)');
  }

  // ================================================================== the SR-71A on the strip: pilot, RSO, outside
  if (P('sr71')) {
    await h.goto('?debug&auto&kb&peace&res=0.6&fly=sr71');
    await h.waitFor("window.__G && __G.G.state==='play' && __G.G.craft==='sr71'", 60000); await h.wait(2000);
    await install(h);
    await h.eval('(window.S = __G.sr71C, window.P = S.P, window.A = P.A, P.view = "cockpit", __G.sr71C.holdLook = true, 1)');
    await look(h, 0, 0, 1200); await fp(h, 'sr71-pilot-ahead');
    for (const [n, y, p] of [['panel', 0, -0.5], ['left-console', 0.9, -0.35], ['right-console', -0.9, -0.35], ['left-window', 1.5, -0.05], ['right-window', -1.5, -0.05], ['up', 0, 0.6], ['lap', 0, -1.05], ['behind', 3.0, -0.1]]) { await look(h, y, p); await h.shot('sr71-pilot-' + n); }
    await h.eval('(P.seat = 1, 1)'); await look(h, 0, 0, 800); await fp(h, 'sr71-rso-ahead');
    for (const [n, y, p] of [['panel', 0, -0.5], ['left', 1.2, -0.2], ['right', -1.2, -0.2], ['up', 0, 0.6], ['behind', 3.0, -0.1]]) { await look(h, y, p); await h.shot('sr71-rso-' + n); }
    await unhold(h);
    await h.eval('(P.seat = 0, P.view = "chase", 1)'); await h.wait(1500); await h.shot('sr71-chase-on-the-strip');
    for (const [n, p, t] of [['front-quarter', [25, 5, -35], [0, 0, 0]], ['side', [40, 3, 0], [0, 0, 0]], ['rear', [-15, 6, 30], [0, 1, 0]], ['nose-gear-close', [-4, -1, -18], [0, -2.2, -14]], ['main-gear-close', [6, -1, 2], [2.5, -2.2, 3]], ['canopies-close', [5, 2.5, -16], [0, 1, -14]], ['underside-low', [15, -1.8, -5], [0, -1.2, 0]], ['chines-nose-close', [6, 0.5, -22], [0, -0.3, -16]]]) await cam(h, 'sr71-ext-' + n, '__G.sr71C', p, t);
    await gap(h, 'the SR-71 on the strip', 'P.model.group');
    await off(h);
    await h.key('tap', 'KeyY'); if (await h.waitFor('__G.G.craft === "foot"', 10000)) { await h.wait(800); await h.eval("(__G.marine.view = 'first', 1)"); await fp(h, 'fp-sr71-from-the-strip'); await third('tp-sr71-from-the-strip'); }
  }

  // ================================================================== the cave: in by the shaft, down by the reservoir, on the pad
  if (P('cave')) {
    await h.goto('?debug&kb&peace&thrust=0&res=0.6');
    await h.waitFor('window.__G && __G.G.mode==="thrust"', 30000);
    await install(h);
    await h.eval('(clearInterval(window.__hov), window.__hc = 0.54, window.__hy2 = null, window.__hl = __G.war.time, window.__hov = setInterval(() => { const T = __G.T, dt = __G.war.time - __hl; if (__G.G.mode !== "thrust" || !T.alive || T.landed) { __hl = __G.war.time; __hy2 = null; return; } if (dt <= 0) return; __hl = __G.war.time; if (__hy2 === null || T.vy > -0.5 && __hy2 > T.y + 4) __hy2 = T.y; const e = Math.max(-2, Math.min(2, (__hy2 - T.y) * 0.6)) - T.vy; __hc = Math.min(0.85, Math.max(0.4, __hc + e * 0.3 * dt)); __G.HI.setCollective(Math.min(0.95, Math.max(0.3, __hc + e * 0.03))); }, 16), __G.H.rpm = 1, 1)');
    await h.waitFor('__G.camB > 0.99', 120000); await h.wait(1000);
    await h.shot('cave-entry'); await h.notblank(0.02);
    await h.eval('(__G.cockpitCam = true, 1)'); await h.wait(900); await h.shot('cave-cockpit'); await h.eval('(__G.cockpitCam = false, 1)');
    const land = (x, floorY) => `(() => { const T = __G.T; for (const u of T.turrets) { u.alive = false; u.mesh.visible = false; } T.tb.length = 0; T.pod.attached = false; Object.assign(T, { x: ${x}, y: ${floorY} + 0.78, vx: 0, vy: 0, ang: 0, w: 0, landed: true, guide: 0 }); __G.HI.setCollective(0); return [T.x, T.y]; })()`;
    const home = await h.eval('__G.T.base.kind === "home"');
    const spot = await h.eval(home ? '[__G.T.lvl.tanks[1].x - 5, __G.T.lvl.padTop]' : '[__G.T.lvl.orb.x - 3.2, Math.floor(__G.T.lvl.orb.y)]');
    await h.eval(land(spot[0], spot[1])); await h.wait(1500);
    await h.shot(home ? 'cave-reservoir' : 'cave-pod');
    await h.eval('(__G.cockpitCam = true, 1)'); await h.wait(900); await h.shot('cave-landed-cockpit'); await h.eval('(__G.cockpitCam = false, 1)');
    await h.eval(land('__G.T.lvl.start.x', '__G.T.lvl.padTop')); await h.wait(1500);
    await h.shot('cave-pad');
    await h.eval('(clearInterval(window.__hov), 1)');
  }

  // ================================================================== under water: the swimmer at the surface, the dive, the seabed, back up
  if (P('water')) {
    await h.goto('?debug&auto&kb&peace&res=0.6&sealife=medium&sea=4');
    await h.waitFor("window.__G && __G.G.state==='play'", 60000); await h.wait(1500);
    await install(h);
    await h.eval(`(() => { const g = __G, I = g.ISLANDS[0]; let spot = null;
      for (let k = 0; k < 16 && !spot; k++) { const ang = k / 16 * 6.283, cx = Math.cos(ang), cz = Math.sin(ang);
        for (let d = 50; d < I.r * 2.5 && !spot; d += 2) { const x = I.x + cx * d, z = I.z + cz * d, b = g.terrainH(x, z);
          if (b < -6 && b > -9 && g.terrainH(x + cx * 12, z + cz * 12) < -5 && g.terrainH(x + cx * 30, z + cz * 30) < -6) spot = { x, z, bed: b, yaw: Math.atan2(-cx, -cz) }; } }
      if (!spot) return null; window.__swimSpot = spot;
      g.toHeli(); g.H.reset(new g.THREE.Vector3(I.x - 100, 140, I.z - 180), 0, false, 1); g.HI.setCollective(.45);
      g.foot.spawnAt({ x: spot.x, y: -1.3, z: spot.z, yaw: spot.yaw }, { force: true });
      g.crafts.control('foot', 0, g.crafts.active.id); g.marine.view = 'first'; g.marine.aim(spot.yaw, -.08); return spot; })()`, 'the shelf');
    if (await h.waitFor('__G.foot.W.swim', 120000)) {
      await h.wait(1500); await fp(h, 'water-surface-swimmer'); await third('tp-water-surface-swimmer');
      await h.eval('(__G.marine.aim(__swimSpot.yaw, -1.0), 1)'); await h.wait(700); await h.shot('water-surface-look-down');
      await h.key('down', 'KeyC');
      try {
        if (await h.waitFor('__G.sealife.under && __G.sealife.camDepth > 2', 240000)) {
          await h.wait(2500);
          await h.eval('(__G.marine.aim(__swimSpot.yaw, -0.1), 1)'); await h.wait(700); await fp(h, 'water-underwater'); await h.notblank(0.02);
          await h.eval('(__G.marine.aim(__swimSpot.yaw, -1.0), 1)'); await h.wait(700); await h.shot('water-underwater-seabed');
          await h.eval('(__G.marine.aim(__swimSpot.yaw, 0.8), 1)'); await h.wait(700); await h.shot('water-underwater-up-at-the-surface');
          await h.eval('(__G.marine.aim(__swimSpot.yaw, -0.1), 1)'); await third('tp-water-underwater');
        }
      } finally { await h.key('up', 'KeyC'); }
      await h.waitFor('!__G.sealife.under', 240000); await h.wait(1000); await h.shot('water-resurfaced');
    }
  }
  await h.eval(`(() => { const r = __G.renderer.info.render; return { calls: r.calls, tris: r.triangles, fps: document.getElementById('dbg') && document.getElementById('dbg').textContent }; })()`);
}
