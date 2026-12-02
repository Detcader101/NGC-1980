#!/usr/bin/env node
// Golden traces for main.js's helicopter layer (updateHeli and what it calls; the craft entry heliC; doSwitch,
// toggleEngine, hurtHeli, killPlayerZ, serviceAt / service / refuelAtBase, advise, heliLook, heliPanel, hueyLine,
// hueyHint, hueySound, resetZarch, pickSwitch / operateSwitch). Rust side: native/crates/ngc-air/src/hueygame.rs, test
// native/crates/ngc-air/tests/hueygame_golden.rs.
//
//   node tools/golden/air/hueygame.mjs
//
// main.js cannot be loaded under Node: its functions are cut out of its text between anchor lines and compiled against
// the real flight model (hueyfm.js), input layer and systems (heli.js), damage model (damage.js), M130 dispenser
// (cm.js createDispenser) and reflex sight (hueysight.js), and a recording stub world for every other free variable
// (see _support/hueymain.mjs for the segments and their anchors). The rotor-wash block is the world's (__wash).
//
// A record is one call of the layer's API from a recorded state: the state before (the flight model whole, the
// input's closure, the systems, the damage model, the helicopter's part of Z and G, the dispenser, the sight, the
// world's mutable state), the world's facts during the call, the dice it drew, the tape of every effect it had on the
// world in order (with what the world answered), its answer, the state after; an update also carries what the views
// show after it (heliLook, heliPanel, hueyHint, hueyLine).
import { writeGolden, report, useThree, game, seedRandom } from '../lib.mjs';
import { instrument } from './_support/instrument.mjs';
import { installCanvasStub } from '../models/_support/canvas-stub.mjs';
import { SEGMENTS, compile } from './_support/hueymain.mjs';

installCanvasStub();
useThree();
instrument({
  'hueyfm.js': [['  return H;\n}\n', '  H.__hidden = { get slip() { return slip; }, get wasDown() { return wasDown; } };\n  return H;\n}\n']],
  'heli.js': [['  return api;\n}\n', '  api.__hidden = { get sas() { return sas; }, get sasByUser() { return sasByUser; }, get collKb() { return collKb; }, get collSrc() { return collSrc; }, get lastHw() { return lastHw; }, kb, I };\n  return api;\n}\n']],
});
const THREE = await import('three');
const { createHeliSim, createHeliInput, createHeliSystems, fuelBurnPct, HELI } = await game('heli.js');
const { createDamage, PARTS } = await game('damage.js');
const { createDispenser, CM } = await game('units/defence/cm.js');
const { buildHueySight } = await game('hueysight.js');
const MAIN = compile();

// ------------------------------------------------------------------------------------------------ the stub world
// pure functions of position (the Rust test has the same): sloping ground, the sea west of x = -200, the carrier's
// deck (a moving surface) at x 300..400, |z| < 30, a cave's hole at (700, 0)
const inDeck = (x, z) => x > 300 && x < 400 && z > -30 && z < 30;
const groundY = (x, z) => inDeck(x, z) ? 12 : x < -200 ? -6 : 0.5 + x * 0.002 + z * 0.001;
const waterAt = (x, z) => !inDeck(x, z) && x < -200;
const DECK_SV = { vx: 1.5, vy: 0, vz: 0, w: 0, cx: 350, cz: 0 };
const PADS0 = [{ x: 0, z: 0, r: 14, owner: 1, name: 'HOME' }, { x: 150, z: 0, r: 14, owner: 2, name: 'IRONHOLD' }, { x: -100, z: 100, r: 14, owner: 1, name: 'FARPAD' }, { x: 60, z: -80, r: 14, owner: 0, name: 'GREENISLE' }];
const ISLAND_SETS = [
  [{ owner: 1, cave: false, pad: { x: 0, z: 0 }, name: 'HOME', kind: 'hq' }, { owner: 2, cave: false, pad: { x: 150, z: 0 }, name: 'IRONHOLD', kind: 'factory' },
    { owner: 0, cave: false, pad: { x: 60, z: -80 }, name: 'GREENISLE', kind: 'fuel' }, { owner: 2, cave: true, pad: { x: 700, z: 30 }, name: 'DEEPROCK', kind: 'fortress' }],
  [{ owner: 1, cave: false, pad: { x: 0, z: 0 }, name: 'HOME', kind: 'hq' }, { owner: 2, cave: false, pad: { x: -900, z: 1300 }, name: 'FARHOLD', kind: 'radar' },
    { owner: 2, cave: false, pad: { x: 400, z: 300 }, name: 'NEARHOLD', kind: 'mystery' }],
  [{ owner: 1, cave: false, pad: { x: 0, z: 0 }, name: 'HOME', kind: 'hq' }, { owner: 2, cave: true, pad: { x: 700, z: 30 }, name: 'DEEPROCK', kind: 'fortress' }],
  [{ owner: 1, cave: false, pad: { x: 0, z: 0 }, name: 'HOME', kind: 'hq' }],
];
const HOLE = { x: 700, z: 0, r2: 625, h: 30, name: 'HOLE7' };
const holeOf0 = (x, z) => (x - HOLE.x) * (x - HOLE.x) + (z - HOLE.z) * (z - HOLE.z) < HOLE.r2 ? HOLE : undefined;
const KIND_NAME = { hq: 'HEADQUARTERS', fortress: 'CAVE FORTRESS', fuel: 'FUEL', factory: 'FACTORY', radar: 'RADAR' };
const lerp = (a, b, t) => a + (b - a) * t;   // main.js, verbatim
const rnd = (a = 1, b) => b === undefined ? Math.random() * a : a + Math.random() * (b - a);   // main.js, verbatim
const v3 = v => [v.x, v.y, v.z];

// the facts a call sees (the Rust replay world answers the same); the defaults
const FACTS0 = { craft: 'heli', state: 'play', mode: 'zarch', over: false, bench: false, benchAI: false, Talive: true, inside: true, chaseCam: false, casing: true,
  hueySfx: true, sfxHit: true, activeAir: false, cam: [0, 5, 20], now: 0, airMass: 0, sling: false, cold: false, spawn: { x: 0, y: 0.5, z: 0, yaw: 0 }, carrierSinking: false,
  battleship: null, bship: 0, islands: 0, dropLevel: 0.6, aiDest: null, aiCtl: null, aiPhaseAfter: null, helmAfter: null, dropAfter: null, armCk: false, craftSwitches: false, craftClick: false,
  dropCockpitView: false, hits: [], ckVisible: true, activeNone: false };

const cases = [];
function flight(name, { seed = 1, sight = true, setup }) {
  const W = { facts: { ...FACTS0 }, tape: [], locked: false };
  const F = () => W.facts;
  const rec = (...a) => W.tape.push(a);
  seedRandom(seed);
  const R0 = Math.random; let tap = null;
  Math.random = () => { const v = R0(); if (tap) tap.push(v); return v; };
  Object.defineProperty(globalThis, 'performance', { value: { now: () => F().now }, configurable: true, writable: true });
  // the game's objects
  const H = createHeliSim();
  let keys = new Set();
  const CTL = { state: {}, toggle() {} };
  const hw = { on: false };
  const HI = createHeliInput({ keyDown: (...c) => c.some(k => keys.has(k)), CTL, hwOn: () => hw.on, say: (t, s) => rec('say', t, s) });
  const D = createDamage();
  const G = { craft: 'heli', heliStowed: false, light: false, res: 250, rockets: 16, bombs: 6, cargo: 0, state: 'play', mode: 'zarch', fuel: 100, over: false };
  const SY = createHeliSystems({ D, G, say: (t, s) => rec('say', t, s) });
  const Z = { pos: new THREE.Vector3(0, 1.4, 0), vel: new THREE.Vector3(), lean: new THREE.Vector2(), facing: new THREE.Vector2(0, -1), aim: new THREE.Vector3(0, 0, -1), aimOff: new THREE.Vector2(), hd: 0, throttle: 0, landed: true, alive: true, deadT: 0, fireCd: 0 };
  const T = { get alive() { return F().Talive; } };
  // G's fields the world owns are facts; the helicopter's are G's own
  for (const k of ['craft', 'state', 'mode', 'over', 'bench', 'benchAI']) Object.defineProperty(G, k, { get: () => F()[k], set: v => { F()[k] = v; }, enumerable: true });
  const drop = { controlling: false, active: false, flying: false, deck: { name: 'dropdeck', group: { get visible() { return F().ckVisible ?? true; } }, hitBoxes: [] },
    get cockpitView() { return F().dropCockpitView; },
    update(dt, ctl) { rec('drop.update', dt, [ctl.cx, ctl.cy, ctl.pedal, ctl.coll]); const a = F().dropAfter; if (a) Object.assign(drop, a); },
    engineLevel() { return F().dropLevel; }, clickSwitch(id, alt) { rec('drop.clickSwitch', id, alt); } };
  const helm = { active: false, update(dt, ctl, k) { rec('helm.update', dt, [ctl.cx, ctl.cy, ctl.pedal, ctl.coll], k.up, k.down); const a = F().helmAfter; if (a !== null) helm.active = a; } };
  const heliAI = { phase: 'off', get dest() { return F().aiDest; },
    step(h, dt) { const a = F().aiCtl; rec('heliAI.step', dt, a ? { ...a } : null); const p = F().aiPhaseAfter; if (p) heliAI.phase = p; return a ? { ...a } : null; },
    off() { rec('heliAI.off'); heliAI.phase = 'off'; } };
  const slingExt = (h, Hs, Fw, Tw) => { Fw.y -= 2000; Fw.x -= 40 * Hs.vel.x; Tw.z += 300; };
  const airlift = { mass: () => F().airMass, ext: () => F().sling ? slingExt : null, update(dt, piloted, ctl, alive) { rec('airlift.update', dt, piloted, !!ctl.winch, alive); }, lost() { rec('airlift.lost'); } };
  const carrier = { get sinking() { return F().carrierSinking ? 1 : undefined; } };
  const war = { carrier, get battleship() { const b = F().battleship; return b ? { p: { x: b[0], z: b[1] }, sinking: undefined } : null; }, E: { get bship() { return F().bship; } },
    shipAt: (x, z) => inDeck(x, z) ? carrier : null, surfVel: (x, z) => inDeck(x, z) ? { ...DECK_SV } : null,
    fireBullet: (p, v) => rec('fireBullet', v3(p), v3(v)), fireRocket: (p, v) => rec('fireRocket', v3(p), v3(v)), dropBomb: (p, v) => rec('dropBomb', v3(p), v3(v)) };
  const fx = { flash: (x, y, z, s) => rec('flash', [x, y, z], s), explode: (x, y, z, s, o) => rec('explode', [x, y, z], s, o), get casing() { return F().casing ? (...a) => rec('casing', a) : undefined; } };
  const sfx = { ui: k => rec('sfx', 'ui', k), refuel: () => rec('sfx', 'refuel'), boom: x => rec('sfx', 'boom', x), shot: () => rec('sfx', 'shot'), dock: () => rec('sfx', 'dock'),
    engine: x => rec('sfx', 'engine', x), blip: (...a) => rec('sfx', 'blip', ...a),
    get hit() { return F().sfxHit ? () => { rec('sfx', 'hit'); return true; } : undefined; },
    get huey() { return F().hueySfx ? o => rec('sfx', 'huey', { ...o }) : undefined; } };
  const say = (t, s) => rec('say', t, s), feed = (t, kind = 'info') => rec('feed', t, kind);
  const PADS = PADS0.map(p => ({ x: p.x, z: p.z, r: p.r, isl: { owner: p.owner, name: p.name } }));
  const ISLANDS = new Proxy([], { get: (_, k) => { const a = ISLAND_SETS[F().islands]; const v = a[k]; return typeof v === 'function' ? v.bind(a) : v; } });
  const sightObj = sight ? buildHueySight({ eye: new THREE.Vector3(0.55, 0.16, -1.95), M: () => new THREE.MeshBasicMaterial(), hit: (id, w, h, d, x, y, z, p) => { const o = new THREE.Object3D(); p.add(o); return o; } }) : undefined;
  const cockpit = { name: 'heli', press: id => rec('cockpit.press', id), group: { get visible() { return F().inside; } }, sight: sightObj, hitBoxes: [] };
  const canvas = {};
  const document = { get pointerLockElement() { return W.locked ? canvas : null; }, exitPointerLock() { rec('exitPointerLock'); W.locked = false; } };
  const zCam = { get position() { return new THREE.Vector3(...F().cam); } };
  const toWorld = (def, p, out = { x: 0, y: 0, z: 0 }) => { const f = def.frame ? def.frame({ x: 0, y: 0, z: 0, yaw: 0 }) : null; if (!f) return null; const c = Math.cos(f.yaw), s = Math.sin(f.yaw); out.x = f.x + p[0] * c + p[2] * s; out.y = f.y + p[1]; out.z = f.z - p[0] * s + p[2] * c; out.yaw = f.yaw; return out; };   // craft.js host.toWorld, verbatim
  const activeCraft = { get kind() { return F().activeAir ? 'air' : 'ground'; }, hurt: (a, why) => rec('active.hurt', a, why), get click() { return F().craftClick ? id => rec('active.click', id) : undefined; },
    get switches() { return F().craftSwitches ? () => ({ name: 'craft', group: { get visible() { return F().ckVisible ?? true; } }, hitBoxes: [] }) : undefined; }, cockpitObj: () => ({ name: 'armour', group: { get visible() { return F().ckVisible ?? true; } }, hitBoxes: [] }) };
  const crafts = { register: def => def, toWorld, get active() { return F().activeNone ? null : activeCraft; } };
  const head = { yaw: 0.3, pitch: -0.2 };
  const JP = { cockpit: { name: 'jet', group: { get visible() { return F().ckVisible ?? true; } }, hitBoxes: [] }, click: id => rec('JP.click', id) };
  const tomcatC = { cockpitObj: () => ({ name: 'tomcat', group: { get visible() { return F().ckVisible ?? true; } }, hitBoxes: [] }), click: id => rec('tomcatC.click', id) };
  const armCk = () => F().armCk ? activeCraft.cockpitObj() : null;
  let picked = null;
  const switchRay = { ray: { copy() {} }, setFromCamera() {}, intersectObjects(boxes) { return F().hits.map(([distance, sw]) => ({ distance, object: { userData: { sw } } })); } };
  const shipMesh = { set visible(v) { rec('showHeli', v); } }, shipShadow = { visible: true };
  const params = { has: k => k === 'cold' ? F().cold : false };
  const vals = {
    H, HI, SY, D, G, Z, T, kd: (...c) => c.some(k => keys.has(k)), CTL, drop, helm, heliAI, heliAIenv: {}, airlift, war, groundY, waterAt, fx, rnd, lerp,
    sfx, say, sayMsg: (t, s) => say(t, s), feed, voices: { event: k => rec('voice', k) }, holeOf: holeOf0, enterCave: hb => rec('enterCave', hb.name),
    autoNext: () => rec('autoNext'), onUnitLost: (id, why, mine) => rec('onUnitLost', id, why, mine), cancelRescue: () => rec('cancelRescue'),
    updateRescue: (dt, landed, inCave) => rec('updateRescue', dt, landed, inCave), callLogistics: () => rec('callLogistics'), addScore: n => rec('addScore', n), _aimR: new THREE.Vector3(),
    fuelBurnPct, HELI, PARTS, PADS, ISLANDS, KIND_NAME, RES_MAX: 600, ROCKETS_MAX: 16, BOMBS_MAX: 6, cockpit, document, zCam, crafts, THREE,
    createDispenser, setMapSize: () => rec('setMapSize'), heliHome: () => rec('heliHome'), head, JP, tomcatC, armCk, switchRay, canvas, mouseNdc: {}, _ndc0: {},
    spawnSpot: () => ({ ...F().spawn }), params, shipMesh, shipShadow, performance: { now: () => F().now },
    RWR: { the: 'war\'s' },
    __wash: (P, dt) => rec('wash', P.x, P.z, H.agl, H.rpm, H.thrust, dt),
    __W: { cockpitCam: true, chaseCam: false, bigMap: false },
  };
  const { FREE } = MAINFREE;
  const M = MAIN(...FREE.map(k => { if (!(k in vals)) throw new Error('no stub for ' + k); return vals[k]; }));
  Object.defineProperty(F(), 'chaseCam', { get: () => M.chaseCam, set: v => { M.chaseCam = v; }, enumerable: true });

  // ---------------------------------------------------------------------------------------------- snapshots
  const NUMS = ['omega', 'n1', 'n2', 'egt', 'gasP', 'qEng', 'torque', 'fuelFlow', 'n1i', 'lit', 'li', 'liT', 'tx', 'ty', 'bx', 'by', 'ct', 'thrust',
    'qRotor', 'qTail', 'tailT', 'mu', 'stall', 'vrs', 'ge', 'etl', 'mastBump', 'coll', 'agl', 'contacts', 'vib', 'ias', 'slip', 'nz', 'alt', 'fuelKg', '_t'];
  const BOOLS = ['run', 'clutch', 'starter', 'hung', 'landed', 'driven', 'engine', 'lowRpm', 'settle'];
  const OPT = ['lc', 'aRet', 'trLi', 'dn2', 'n2p', 'hotGrip', 'hotT', 'qShaft', '_nsum', 'extraMass'];
  const snapH = () => {
    const s = { pos: v3(H.pos), vel: v3(H.vel), q: [H.q.x, H.q.y, H.q.z, H.q.w], w: v3(H.w), c: { ...H.c } };
    for (const k of NUMS) s[k] = H[k];
    for (const k of BOOLS) s[k] = H[k];
    for (const k of OPT) if (H[k] !== undefined) s[k] = H[k];
    if (H.tailHit !== undefined) s.tailHit = !!H.tailHit;
    s.dead = H.dead || ''; s.hslip = H.__hidden.slip.map(p => [p[0], p[1]]); s.wasDown = H.__hidden.wasDown; s.tStep = H.tStep ?? null;
    s.events = H.events.map(e => ({ e: e.e, vy: e.vy ?? null, hs: e.hs ?? null }));
    return s;
  };
  const snapHI = () => { const h = HI.__hidden; return { sas: h.sas, sasByUser: h.sasByUser, collKb: h.collKb, collSrc: h.collSrc, lastHw: h.lastHw ?? null, kb: { ...h.kb }, I: { ...h.I }, stickUsed: !!HI.stickUsed }; };
  const snapS = () => ({ bat: SY.bat, gen: SY.gen, inv: SY.inv, gov: SY.gov, trim: SY.trim, lowRpmAudio: SY.lowRpmAudio, starterKey: SY.starterKey, starterLatch: SY.starterLatch,
    grip: SY.grip, beep: SY.beep, auto: SY.auto, quick: SY.quick, volts: SY.volts, amps: SY.amps, ac: SY.ac, cautions: [...SY.cautions], mcSeen: [...SY.mcSeen],
    masterCaution: SY.masterCaution, rpmWarn: SY.rpmWarn, horn: SY.horn, engOilP: SY.engOilP, engOilT: SY.engOilT, xmsnOilP: SY.xmsnOilP, xmsnOilT: SY.xmsnOilT, n2Prev: SY.n2Prev, fuelSw: SY.fuelSw, hyd: SY.hyd });
  const snapD = () => ({ hp: PARTS.map(p => D.hp[p.id]), fire: D.fire, fireT: D.fireT, bottles: D.bottles, engineSwitch: D.engineSwitch, hydBoost: D.hydBoost });
  const snapCtl = c => c ? { cx: c.cx, cy: c.cy, pedal: c.pedal, coll: c.coll, sas: c.sas, fire: c.fire, winch: c.winch, rocket: c.rocket, bomb: c.bomb, hatX: c.hatX, hatY: c.hatY, source: c.source,
    raw: c.raw ? [c.raw.cx, c.raw.cy, c.raw.pedal] : null, press: c.press ? { ...c.press } : null, throttle: c.throttle, starter: c.starter, starterV: c.starterV, fuel: c.fuel, gov: c.gov, beep: c.beep, quick: c.quick } : null;
  const snapZ = () => ({ pos: v3(Z.pos), vel: v3(Z.vel), facing: [Z.facing.x, Z.facing.y], landed: Z.landed, lean: [Z.lean.x, Z.lean.y], throttle: Z.throttle, ctl: snapCtl(Z.ctl),
    aimOff: [Z.aimOff.x, Z.aimOff.y], aim: v3(Z.aim), alive: Z.alive, deadT: Z.deadT, handedOn: !!Z.handedOn,
    svc: Z.svc ? { name: Z.svc.name, deck: !!Z.svc.deck, pad: Z.svc.pad ? PADS.indexOf(Z.svc.pad) : null } : null,
    fireCd: Z.fireCd, rkCd: Z.rkCd ?? 0, bmCd: Z.bmCd ?? 0, rkSide: Z.rkSide ?? 0, rearmT: Z.rearmT ?? 0, refuelling: !!Z.refuelling, unloaded: Z.unloaded ?? 0,
    lastDeath: Z.lastDeath ? { ...Z.lastDeath } : null });
  const snapG = () => ({ fuel: G.fuel, cargo: G.cargo, rockets: G.rockets, bombs: G.bombs, light: G.light, heliColl: G.heliColl ?? null, heliStowed: G.heliStowed, advT: G.advT ?? null });
  const cmH = M.cmH;
  const snapCm = () => ({ flare: cmH.flare, chaff: cmH.chaff, queue: [...cmH.queue], t: cmH.t, port: cmH.port, lastT: cmH.lastT, last: cmH.last, armed: cmH.armed, rearmT: cmH.rearmT });
  const snapW = () => ({ res: G.res, helm: helm.active, drop: { controlling: drop.controlling, active: drop.active, flying: drop.flying }, aiPhase: heliAI.phase,
    cockpitCam: M.cockpitCam, chaseCam: M.chaseCam, bigMap: M.bigMap, locked: W.locked, head: [head.yaw, head.pitch] });
  const snap = () => ({ H: snapH(), HI: snapHI(), SY: snapS(), D: snapD(), Z: snapZ(), G: snapG(), cm: snapCm(), sight: sightObj ? { ...sightObj.state } : null, W: snapW() });
  const cmSeen = { f: CM.flares.length, c: CM.chaff.length };
  const views = hover => {
    const look = M.heliLook(), panel = M.heliPanel(hover);
    const c = Z.ctl || {};
    const ias = Math.hypot(Z.vel.x, Z.vel.z) * 1.944, hdg = ((H.heading() * 180 / Math.PI) + 360) % 360;
    const { rwr, cm, sw, ctl, ...p } = panel;
    return { look: { ...look, aim: v3(look.aim) }, panel: { ...p, cautions: [...p.cautions], sw: { ...sw }, ctl: { ...ctl } }, hint: M.hueyHint(), line: { ias, hdg, agl: H.agl, sas: !!c.sas, source: c.source || '', text: M.hueyLine(ias, hdg, H.agl, c) } };
  };

  // ---------------------------------------------------------------------------------------------- calls
  const c = { name, input: { seed, sight, pads: PADS0, islandSets: ISLAND_SETS, hole: HOLE, deckSv: DECK_SV }, calls: [] }; cases.push(c);
  let frame = 0;
  /** One API call, recorded. */
  function call(op, args, fn, { keep = true, withViews = false, hover = null } = {}) {
    const facts = JSON.parse(JSON.stringify({ ...F() }));
    const before = snap(); W.tape = []; tap = [];
    const ret = fn();
    // the dispenser's cartridges went into cm.js's lists
    while (CM.flares.length > cmSeen.f) { const f = CM.flares[cmSeen.f++]; rec('dropCM', 'flare', [f.x, f.y, f.z], [f.vx, f.vy, f.vz]); }
    while (CM.chaff.length > cmSeen.c) { const f = CM.chaff[cmSeen.c++]; rec('dropCM', 'chaff', [f.x, f.y, f.z], [f.vx, f.vy, f.vz]); }
    const draws = tap; tap = null;
    if (!keep) return ret;
    const r = { op, args, facts, input: null, before, draws, tape: W.tape, ret: ret === undefined ? null : ret, after: snap() };
    if (withViews) r.views = views(hover);
    c.calls.push(r);
    W.tape = [];   // what happens between calls (the harness's own actions) belongs to no record
    return ret;
  }
  const api = {
    H, HI, SY, D, G, Z, M, W, F, sightObj, heliAI, drop, helm,
    set keys(k) { keys = new Set(k); }, set ctl(s) { CTL.state = s; }, set hw(v) { hw.on = v; },
    /** updateHeli(dt, inp, piloted) through the craft entry (update / idle), sampled every `every` frames and when anything but the routine happened */
    update(dt, piloted = true, { fire = false, every = 6, force = false, hover = null } = {}) {
      frame++;
      const inp = piloted ? { fire } : null;
      const routine = new Set(['wash', 'airlift.update', 'updateRescue', 'sfx', 'drop.update', 'helm.update']);
      const facts = JSON.parse(JSON.stringify({ ...F() }));
      const before = snap(); W.tape = []; tap = [];
      if (piloted) M.heliC.update(dt, inp); else M.heliC.idle(dt);
      while (CM.flares.length > cmSeen.f) { const f = CM.flares[cmSeen.f++]; rec('dropCM', 'flare', [f.x, f.y, f.z], [f.vx, f.vy, f.vz]); }
      while (CM.chaff.length > cmSeen.c) { const f = CM.chaff[cmSeen.c++]; rec('dropCM', 'chaff', [f.x, f.y, f.z], [f.vx, f.vy, f.vz]); }
      const draws = tap; tap = null;
      const odd = W.tape.some(e => !routine.has(e[0]) || (e[0] === 'sfx' && e[1] !== 'huey'));
      if (force || odd || frame % every === 0) c.calls.push({ op: 'update', args: [dt, piloted], facts, input: piloted ? { keys: [...keys], ctl: CTL.state, hw: hw.on, fire } : null, before, draws, tape: W.tape, ret: null, after: snap(), views: views(hover) });
      W.tape = [];
    },
    call,
    /** move the helicopter (a harness action, not a call: the next record starts from the state it leaves) */
    place({ pos, vel = [0, 0, 0], yaw = 0, pitch = 0, roll = 0, landed = false }) {
      H.pos.set(...pos); H.vel.set(...vel); H.w.set(0, 0, 0); H.q.setFromEuler(new THREE.Euler(pitch, yaw, roll, 'YXZ')); H.landed = landed; H.settle = landed;
      Z.pos.copy(H.pos); Z.vel.copy(H.vel);
    },
  };
  setup(api);
  Math.random = R0;
}
const MAINFREE = await import('./_support/hueymain.mjs');

// ------------------------------------------------------------------------------------------------ the flights
const run = (a, secs, f, opts = {}) => { const dt = opts.dt || 1 / 60; for (let t = 0; t < secs; t += dt) { const o = f ? f(t) : null; a.update(dt, opts.piloted ?? true, { every: Math.max(opts.every ?? 12, 1), ...(o || {}) }); } };

// from the home pad, hot at flight idle: the throttle rolls on, lift-off, hover, the advisor; set down on a friendly pad
// with low fuel, fuel drums aboard, damage and spent weapons: refuel, unload (score), repair, rearm, the M130 reloads
flight('pad-flight', { seed: 11, setup: a => {
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  run(a, 12, t => { a.keys = t > 9 && t < 10.6 ? ['Space'] : []; });
  run(a, 8, t => { a.keys = t > 3 && t < 4 ? ['KeyW'] : t > 5 && t < 5.5 ? ['KeyQ'] : []; });
  a.F().islands = 1;
  run(a, 14, t => { a.keys = t > 1 && t < 2 ? ['KeyD'] : []; });
  a.F().battleship = [-800, 400];
  run(a, 46, null, { every: 200 });
  a.F().battleship = null; a.F().bship = 70.4;
  run(a, 46, null, { every: 200 });
  a.F().bship = 0; a.F().islands = 2;
  run(a, 46, null, { every: 200 });
  a.F().islands = 3;
  run(a, 46, null, { every: 200 });
  a.F().islands = 0;
  a.place({ pos: [-100, 4.5, 100], yaw: 1 });
  a.G.fuel = 40; a.G.cargo = 20; a.G.rockets = 4; a.G.bombs = 2; a.M.cmH.flare = 10; a.M.cmH.chaff = 12;
  a.call('hurtHeli', [0.3, 'SMALL ARMS', 'xmsn'], () => a.M.hurtHeli(0.3, 'SMALL ARMS', 'xmsn'));
  a.keys = ['KeyZ']; a.HI.setCollective(0.35);
  run(a, 30, t => { a.keys = t < 6 ? ['KeyZ'] : []; }, { every: 20 });
  a.G.res = 0.5; a.G.fuel = 90;
  run(a, 3, null, { every: 4 });
} });

// cold and dark on the pad (?cold): the switches one by one, the engine by I (the quick start), the damage switches,
// the fire and its bottle, every toggleEngine branch
flight('switches', { seed: 12, setup: a => {
  a.F().cold = true;
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  run(a, 1, null, { every: 10 });
  for (const id of ['bat', 'gen', 'inv', 'gov', 'gov', 'trim', 'trim', 'lowrpm', 'lowrpm', 'starter', 'starter', 'mc', 'hyd', 'hyd', 'sas', 'sas', 'light', 'light', 'radio', 'sight', 'sightLamp', 'sightLamp', 'sightBril', 'sightBril', 'sightBril', 'sightBril', 'sight', 'fire', 'nothing']) {
    a.call('doSwitch', [id], () => a.M.doSwitch(id)); run(a, 0.2, null, { every: 12 });
  }
  a.call('doSwitch', ['engine'], () => a.M.doSwitch('engine'));
  run(a, 20, null, { every: 15 });
  a.call('toggleEngine', [], () => a.M.toggleEngine());   // running: cut
  run(a, 0.5, null, { every: 10 });
  a.call('toggleEngine', [], () => a.M.toggleEngine());   // the switch off, still running: MAIN FUEL ON
  run(a, 1, null, { every: 10 });
  a.call('hurtHeli', [0.4, 'FLAK', 'engine'], () => a.M.hurtHeli(0.4, 'FLAK', 'engine'));
  a.call('hurtHeli', [0.4, 'FLAK', 'engine'], () => a.M.hurtHeli(0.4, 'FLAK', 'engine'));
  a.call('hurtHeli', [0.2, 'FLAK', 'engine'], () => a.M.hurtHeli(0.2, 'FLAK', 'engine'));
  run(a, 2, null, { every: 10 });
  a.call('doSwitch', ['fire'], () => a.M.doSwitch('fire'));
  a.call('doSwitch', ['fire'], () => a.M.doSwitch('fire'));
  a.call('hurtHeli', [3, 'FLAK', 'engine'], () => a.M.hurtHeli(3, 'FLAK', 'engine'));
  run(a, 3, null, { every: 20 });
  a.call('toggleEngine', [], () => a.M.toggleEngine());   // dead: will not start
  a.call('toggleEngine', [], () => a.M.toggleEngine());
  a.D.reset(); a.F().cold = false;
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  a.call('toggleEngine', [], () => a.M.toggleEngine());   // auto rolling on: cut
  run(a, 3, null, { every: 15 });
  a.call('toggleEngine', [], () => a.M.toggleEngine());   // quick start again
  run(a, 2, null, { every: 15 });
  a.call('refuelAtBase', [], () => a.M.refuelAtBase());
  a.G.fuel = 50;
  a.call('refuelAtBase', [], () => a.M.refuelAtBase());
} });

// in the air on a HOTAS: the door gun (the game's fire and the trigger), the rocket pods to empty, the sight swung down
// by the first pair, bombs to empty, the M130 flares and chaff to empty, the hat aiming the gun, the switch buttons and
// the view button, the starter button, the brass on and off
flight('weapons', { seed: 13, setup: a => {
  a.call('resetZarch', [false, { x: 0, y: 300, z: -300, yaw: 0.3 }], () => a.M.resetZarch(false, { x: 0, y: 300, z: -300, yaw: 0.3 }));
  a.HI.toggleSas(); a.HI.toggleSas(); a.HI.setCollective(0.58);
  a.hw = true; a.W.locked = true; a.F().inside = true;
  const st = (o = {}) => ({ throttle: 0.58, stick: { x: 0.02, y: -0.05 }, rudder: 0, hasPedals: false, source: 'T.FLIGHT HOTAS 4', actions: {}, hatX: 0, hatY: 0, pressed: {}, ...o });
  a.ctl = st();
  run(a, 1, null, { every: 10 });
  run(a, 2, t => { a.ctl = st({ actions: t < 1 ? { fire: true } : {} }); return { fire: t > 1.2 && t < 1.6 }; }, { every: 3 });
  a.G.rockets = 3; a.F().casing = false;
  run(a, 2, t => { a.keys = t < 1.2 ? ['KeyG'] : []; a.ctl = st({ actions: t > 1.5 ? { missile: true } : {} }); }, { every: 12 });
  a.F().inside = false;
  run(a, 0.6, t => { a.keys = ['KeyG']; });
  a.G.bombs = 2;
  run(a, 2.5, t => { a.keys = ['KeyB']; a.ctl = st({ actions: t > 2 ? { bomb: true } : {} }); }, { every: 12 });
  a.keys = [];
  a.M.cmH.flare = 3; a.M.cmH.chaff = 1;
  run(a, 3, t => { a.ctl = st({ pressed: (t > 0.1 && t < 0.12) || (t > 1 && t < 1.02) || (t > 2 && t < 2.02) ? { flare: true, chaff: true } : {} }); }, { every: 12 });
  run(a, 2, t => { a.ctl = st({ hatX: t < 1 ? -1 : 0.5, hatY: t < 1 ? 1 : -0.4 }); return { fire: t > 0.5 }; }, { every: 4 });
  for (const p of [{ gear: true }, { flaps: true }, { hook: true }, { view: true }, { view: true }, { view: true }]) { a.ctl = st({ pressed: p }); run(a, 1 / 60, null, { every: 1 }); a.ctl = st(); run(a, 0.1, null, { every: 3 }); }
  a.F().chaseCam = true; a.W.locked = true;
  a.ctl = st({ pressed: { view: true } }); run(a, 1 / 60, null, { every: 1 }); a.ctl = st({ pressed: { view: true } }); run(a, 1 / 60, null, { every: 1 });
  a.ctl = st({ actions: { wheelbrake: true } }); run(a, 0.3, null, { every: 3 });
  a.ctl = st({ actions: { pickle: true } }); run(a, 0.3, null, { every: 3 });
  a.F().benchAI = true; a.F().aiCtl = { cx: 0.1, cy: -0.1, pedal: 0.05, coll: 0.58 };
  run(a, 0.2, null, { every: 3 });
  a.heliAI.phase = 'fly';
  run(a, 0.5, null, { every: 3 });
  a.F().aiCtl = null; run(a, 0.1, null, { every: 3 });
  a.F().benchAI = false; a.heliAI.phase = 'off';
} });

// enemy fire: random parts (the dice), every message, the bench and another craft active
flight('hurt', { seed: 14, setup: a => {
  a.call('resetZarch', [false, { x: 50, y: 120, z: 50, yaw: -1 }], () => a.M.resetZarch(false, { x: 50, y: 120, z: 50, yaw: -1 }));
  a.HI.setCollective(0.55);
  run(a, 1, null, { every: 10 });
  for (let i = 0; i < 12; i++) { a.call('hurtHeli', [0.2, 'GUNFIRE'], () => a.M.hurtHeli(0.2, 'GUNFIRE')); run(a, 0.25, null, { every: 15 }); }
  a.F().sfxHit = false;
  for (const p of ['tail', 'tail', 'tail', 'fuel', 'rotor', 'rotor', 'rotor', 'rotor', 'avionics']) { a.call('hurtHeli', [0.4, 'MISSILE', p], () => a.M.hurtHeli(0.4, 'MISSILE', p)); run(a, 0.25, null, { every: 15 }); }
  a.F().bench = true; a.call('hurtHeli', [0.4, 'BENCH', 'engine'], () => a.M.hurtHeli(0.4, 'BENCH', 'engine'));
  a.F().bench = false; a.F().craft = 'jet'; a.call('hurtHeli', [0.4, 'IN THE JET', 'engine'], () => a.M.hurtHeli(0.4, 'IN THE JET', 'engine'));
  a.F().craft = 'heli';
  run(a, 30, null, { every: 20 });
} });

// the ways she is lost or hurt by the ground: ditched, crashed, a hard landing, a tail strike, a rotor strike; after a
// loss the crew timer and the next unit (autoNext once, not when the game is over)
function lossFlight(name, seed, place, { secs = 8, over = false, coll = 0.3, after = 4, craft = 'heli', piloted = true } = {}) {
  flight(name, { seed, setup: a => {
    a.call('resetZarch', [false, { x: place.pos[0], y: place.pos[1], z: place.pos[2], yaw: 0 }], () => a.M.resetZarch(false, { x: place.pos[0], y: place.pos[1], z: place.pos[2], yaw: 0 }));
    a.place(place); a.HI.setCollective(coll); a.F().over = over; a.F().craft = craft;
    run(a, secs, null, { every: 6, piloted });
    run(a, after, null, { every: 60, piloted });
  } });
}
lossFlight('ditch', 15, { pos: [-300, 6, 0], vel: [0, -4, 0] });
lossFlight('crash', 16, { pos: [-50, 25, 40], vel: [0, -22, 0] }, { over: true });
lossFlight('hardland', 17, { pos: [30, 5, 30], vel: [3, -4.5, 0] }, { secs: 4, coll: 0.2 });
lossFlight('tailstrike', 18, { pos: [-30, 4, -30], vel: [-6, -2.5, 0], pitch: 0.45 }, { secs: 4, coll: 0.35 });
lossFlight('rotorstrike', 19, { pos: [80, 4.5, -60], vel: [0, -1, 0], roll: 1.25 }, { secs: 4, coll: 0.4 });
lossFlight('parked-crash', 20, { pos: [-60, 40, -60], vel: [0, -10, 0] }, { craft: 'jet', piloted: false, secs: 6 });

// parked: nobody aboard on the home pad, serviced quietly; the crew's AI flies her home and sets her down; the
// dropship's update while it flies; stowed
flight('parked', { seed: 21, setup: a => {
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  a.F().craft = 'jet'; a.G.fuel = 60; a.G.rockets = 10; a.M.cmH.chaff = 5;
  a.call('hurtHeli', [0.3, 'X', 'skids'], () => a.M.hurtHeli(0.3, 'X', 'skids'));
  a.F().craft = 'heli'; a.call('hurtHeli', [0.3, 'X', 'skids'], () => a.M.hurtHeli(0.3, 'X', 'skids')); a.F().craft = 'jet';
  run(a, 8, null, { piloted: false, every: 10 });
  a.F().activeAir = true; run(a, 1, null, { piloted: false, every: 10 });
  a.F().activeAir = false; a.F().hueySfx = false; run(a, 0.5, null, { piloted: false, every: 5 }); a.F().hueySfx = true;
  a.place({ pos: [200, 40, 200], yaw: 2 });
  a.heliAI.phase = 'fly';
  a.F().aiCtl = { cx: 0, cy: 0.02, pedal: 0, coll: 0.5 };
  // the stub's phase is set by the harness: fly, then landed
  run(a, 0.1, null, { piloted: false, every: 1 });
  a.F().aiPhaseAfter = null;
  a.F().dropAfter = null;
  a.place({ pos: [-100, 2.6, 100], yaw: 0, landed: true });
  a.F().aiCtl = { cx: 0, cy: 0, pedal: 0, coll: 0 }; a.F().aiDest = 'FARPAD';
  a.heliAI.phase = 'landed';
  run(a, 3, null, { piloted: false, every: 2 });
  a.heliAI.phase = 'landed'; a.F().aiDest = null;
  run(a, 2, null, { piloted: false, every: 2 });
  a.F().dropAfter = { flying: true };
  run(a, 0.1, null, { piloted: false, every: 1 });
  a.F().dropAfter = { flying: false, active: true };
  run(a, 0.1, null, { piloted: false, every: 1 });
  a.F().dropAfter = { active: false };
  run(a, 0.1, null, { piloted: false, every: 1 });
  a.F().dropAfter = null;
  a.G.heliStowed = true;
  run(a, 0.1, null, { piloted: false, every: 1 }); run(a, 0.1, null, { every: 1 });
  a.G.heliStowed = false; a.F().craft = 'heli';
} });

// on the carrier's deck (a moving surface): serviced as the ALBATROSS; the carrier sinking: not
flight('deck', { seed: 22, setup: a => {
  a.F().spawn = { x: 350, y: 12, z: 0, yaw: 1.2 };
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  a.G.fuel = 70; a.G.bombs = 5;
  run(a, 6, null, { every: 12 });
  a.F().carrierSinking = true;
  run(a, 2, null, { every: 12 });
} });

// the stick on the dropship / the ship's helm: the controls zeroed, the collective kept, the switch buttons ignored,
// the sound of the dropship and the helm, the helm let go
flight('helm-drop', { seed: 23, setup: a => {
  a.call('resetZarch', [false, { x: -40, y: 60, z: 40, yaw: 0 }], () => a.M.resetZarch(false, { x: -40, y: 60, z: 40, yaw: 0 }));
  a.HI.setCollective(0.56);
  run(a, 1, null, { every: 12 });
  a.F().dropAfter = { controlling: true, flying: true };
  run(a, 0.1, null, { every: 1 });
  a.F().dropAfter = null; a.hw = true; a.ctl = { throttle: 0.7, stick: { x: 0.3, y: 0.1 }, actions: { fire: true, missile: true }, pressed: { gear: true, flare: true } };
  run(a, 1, t => { a.keys = ['KeyG', 'KeyB', 'Space']; return { fire: true }; }, { every: 3 });
  a.keys = []; a.ctl = {}; a.hw = false;
  a.F().dropAfter = { controlling: false, flying: false };
  run(a, 0.1, null, { every: 1 });
  a.F().dropAfter = null; a.F().helmAfter = true;
  run(a, 0.1, null, { every: 1 });
  a.F().helmAfter = null;
  run(a, 1, t => { a.keys = t < 0.5 ? ['Space'] : ['ControlLeft']; }, { every: 3 });
  a.F().helmAfter = false;
  run(a, 0.1, null, { every: 1 });
  a.F().helmAfter = null; a.keys = [];
  run(a, 1, null, { every: 12 });
} });

// down into a cave's hole
flight('cave-hole', { seed: 24, setup: a => {
  a.call('resetZarch', [false, { x: 700, y: 40, z: 0, yaw: 0 }], () => a.M.resetZarch(false, { x: 700, y: 40, z: 0, yaw: 0 }));
  a.place({ pos: [700, 31, 0], vel: [0, -3, 0] }); a.HI.setCollective(0.2);
  run(a, 0.6, null, { every: 1 });
} });

// a sling load on the hook (the airlift's force inside the flight model's step) and troops aboard; the cursor over a switch
flight('sling', { seed: 30, setup: a => {
  a.call('resetZarch', [false, { x: -20, y: 60, z: 200, yaw: 0.7 }], () => a.M.resetZarch(false, { x: -20, y: 60, z: 200, yaw: 0.7 }));
  a.HI.setCollective(0.6); a.F().sling = true; a.F().airMass = 400; a.G.cargo = 5;
  run(a, 3, () => ({ hover: 'bat' }), { every: 6 });
} });

// the classic cockpit has no sight: its switches do nothing but click
flight('no-sight', { seed: 29, sight: false, setup: a => {
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  for (const id of ['sight', 'sightLamp', 'sightBril']) a.call('doSwitch', [id], () => a.M.doSwitch(id));
  a.G.rockets = 2; a.keys = ['KeyG']; run(a, 0.1, null, { every: 1 }); a.keys = [];
} });

// out of fuel in the air: the flame-out, FUEL EXHAUSTED; a hot start (the grip open on the starter): the overtemp
flight('fuel-out', { seed: 25, setup: a => {
  a.call('resetZarch', [false, { x: 0, y: 150, z: 400, yaw: 0 }], () => a.M.resetZarch(false, { x: 0, y: 150, z: 400, yaw: 0 }));
  a.HI.setCollective(0.5); a.G.fuel = 0.05;
  run(a, 1.2, null, { every: 12 });
} });
flight('hot-start', { seed: 26, setup: a => {
  a.F().cold = true;
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  for (const id of ['bat', 'engine']) a.call('doSwitch', [id], () => a.M.doSwitch(id));
  a.SY.auto = null; a.SY.grip = 1;
  run(a, 25, t => { a.keys = t < 12 ? ['Home'] : t < 14 ? ['PageDown'] : t < 15 ? ['PageUp'] : []; }, { every: 15 });
} });

// the craft entry: present, frame, enter (foot, command in the air and on the ground, swap), canExit (every refusal),
// exitSpots, exit (on the ground; in the air: the crew takes her home; the big map), bounds, pl, hurt, silence
flight('craft', { seed: 27, setup: a => {
  const C = a.M.heliC;
  a.call('resetZarch', [true], () => a.M.resetZarch(true));
  const q = (n, args, fn) => a.call(n, args, fn);
  const all = () => {
    q('present', [], () => C.present()); q('frame', [], () => { const f = C.frame({}); return { ...f }; });
    q('canExit', [], () => C.canExit()); q('exitSpots', [], () => C.exitSpots());
    q('bounds', [], () => { const b = C.bounds(); return b && b.map(x => ({ x: x.x, z: x.z, yaw: x.yaw, hl: x.hl, hw: x.hw, y0: x.y0, y1: x.y1 })); });
    q('pl', [], () => ({ alive: C.pl.alive(), landed: C.pl.landed(), inCave: C.pl.inCave(), hitR: C.pl.hitR, sight: C.pl.sight }));
  };
  all();
  q('enter', [0, 'foot'], () => C.enter(0, 'foot'));
  run(a, 14, null, { every: 30 });
  all();
  q('enter', [0, 'foot'], () => C.enter(0, 'foot'));
  q('enter', [0, 'swap'], () => C.enter(0, 'swap'));
  a.HI.setCollective(0.7); run(a, 3, null, { every: 30 });
  all();
  q('enter', [0, 'command'], () => C.enter(0, 'command'));
  a.M.bigMap = true;
  q('exit', [], () => C.exit());
  a.F().dropAfter = null;
  a.HI.setCollective(0.1); run(a, 6, null, { every: 30 });
  a.place({ pos: [10, 2.62, 10], landed: true, vel: [2, 0, 0] }); a.H.coll = 0.1; all();
  a.place({ pos: [10, 2.62, 10], landed: true }); a.H.coll = 0.3; all();
  a.H.coll = 0.05; all();
  a.place({ pos: [350, 12 + 2.1, 0], landed: true, vel: [1.5, 0, 0.4] }); all();
  q('enter', [0, 'command'], () => C.enter(0, 'command'));
  a.drop.controlling = true;
  q('canExit', [], () => C.canExit());
  a.F().mode = 'cave'; all(); q('enter', [0, 'command'], () => C.enter(0, 'command')); a.F().mode = 'zarch';
  q('exit', [], () => C.exit());
  q('hurt', [0.3, 'RAM'], () => C.hurt(0.3, 'RAM'));
  q('silence', [], () => C.silence());
  a.F().craft = 'jet'; q('silence', [], () => C.silence()); a.F().hueySfx = false; q('silence', [], () => C.silence());
  a.F().craft = 'heli'; a.F().hueySfx = true;
  a.G.heliStowed = true; all(); q('enter', [0, 'foot'], () => C.enter(0, 'foot')); a.G.heliStowed = false;
  a.Z.alive = false; all(); q('enter', [0, 'foot'], () => C.enter(0, 'foot'));
  a.F().Talive = false; a.F().mode = 'cave'; q('pl', [], () => ({ alive: C.pl.alive(), landed: C.pl.landed(), inCave: C.pl.inCave(), hitR: C.pl.hitR, sight: C.pl.sight }));
  a.F().mode = 'zarch'; a.Z.alive = true;
  a.F().spawn = { x: -100, y: 0.4, z: 100, yaw: 2.5 };
  q('resetZarch', [true], () => a.M.resetZarch(true));
  q('resetZarch', [false], () => a.M.resetZarch(false));
} });

// operateSwitch's routes and pickSwitch's choice of cockpit and its 2.5 m
flight('routes', { seed: 28, setup: a => {
  const combos = [
    { dropCockpitView: true }, { craft: 'jet' }, { craft: 'tomcat' }, { craft: 'heli' }, { craft: 'foot', armCk: true, craftClick: true }, { craft: 'm151', craftClick: true, craftSwitches: true },
    { craft: 'm151' }, { craft: 'heli', inside: false }, { craft: 'jet', ckVisible: false }, { craft: 'foot', activeNone: true },
  ];
  const hitsets = [[], [[1.2, 'bat'], [1.9, 'gen']], [[2.6, 'bat']], [[2.4999, 'inv']]];
  for (const cmb of combos) {
    for (const hits of hitsets) {
      Object.assign(a.F(), FACTS0, cmb, { hits });
      a.call('pickSwitch', [], () => a.M.pickSwitch());
    }
    Object.assign(a.F(), FACTS0, cmb);
    a.call('operateSwitch', ['light', true], () => a.M.operateSwitch('light', true));
  }
  Object.assign(a.F(), FACTS0);
} });

report(writeGolden('air/hueygame.json', { module: 'hueygame', seed: 0, segments: SEGMENTS.map(s => ({ name: s.name, lines: s.lines, sha: s.sha, wash: s.wash || null })), cases }));
