#!/usr/bin/env node
// Golden traces for the craft host: game/js/craft.js `createCraftHost` and the air base's host
// game/js/units/air/basecraft.js `createBaseOps` (attach, add, deploy, status). Rust side: native/crates/ngc-air/src/craft.rs,
// src/base/ops.rs; test native/crates/ngc-air/tests/craft_golden.rs.
//
//   node tools/golden/air/craft.mjs
//
// The crafts are scripted fakes (as tools/basedeploybench.mjs's are): each answers from its spec and logs every call the
// host makes on it, with the arguments. A case is a script of host operations; the record holds each operation's answer
// (or the exception), the calls it made in order, and the host's state after it (active craft, seat, G.craft, the
// avatar's marks). The Rust test builds the same fakes from the same specs and replays the script.
//   - the registry: defaults, a duplicate / missing id, unregister (the active one refused)
//   - control: enter refused / throwing, the previous craft's exit throwing, onSwitch throwing, the same craft again,
//     an unknown id; setActive with an unknown id
//   - seats and doors: toWorld, nearestDoor (reach, a seat's own reach, height, several doors, locked seats, on foot,
//     not present, skip, no frame), seatName, cycleSeat (no seat to go to, locked, refused, both ways)
//   - per frame: update (the active craft, the others' idle, the avatar), afterWar, bounds, PL with and without fields
//   - the base: basedeploybench's fixture for the C-130 and the SR-71 slot with every fault it injects, deploys of an
//     aircraft already out, 'runway' and the default modes, the status lines.
import { useThree, game, writeGolden, report } from '../lib.mjs';

useThree();

globalThis.location ||= { search: '' };
const { createCraftHost } = await game('craft.js');
const { createBaseOps } = await game('units/air/basecraft.js');

const cases = [];
const clone = v => v === undefined ? '(undefined)' : JSON.parse(JSON.stringify(v));

// ------------------------------------------------------------------------------------------------ the fakes
function fake(spec, log) {
  const d = { id: spec.id, out: !!spec.present, fault: spec.fault || '' };
  if (spec.label !== undefined) d.label = spec.label;
  if (spec.kind !== undefined) d.kind = spec.kind;
  if (spec.seats) d.seats = spec.seats.map(s => ({ ...s }));
  d.present = () => d.out;
  if (spec.frame !== undefined) d.frame = out => { log.push([d.id, 'frame']); const f = d.frameAt; if (!f) return null; Object.assign(out, f); return out; };
  d.frameAt = spec.frame || null;
  if (spec.enter !== null) d.enter = (seat, from) => { log.push([d.id, 'enter', seat, from === undefined ? '(undefined)' : from]); if (d.fault === 'enter-throw') throw Error('entry HUD failed'); return d.fault !== 'control-false' && d.fault !== 'park-throw' && d.fault !== 'enter-false'; };
  d.exit = next => { log.push([d.id, 'exit', next ? next.id : null]); if (d.fault === 'exit-throw') throw Error('exit HUD failed'); };
  if (spec.setSeat) d.setSeat = i => { log.push([d.id, 'setSeat', i]); const a = spec.setSeat[i]; return a === 'void' ? undefined : a; };
  d.update = (dt, input) => { log.push([d.id, 'update', dt, input]); };
  if (spec.idle) d.idle = dt => { log.push([d.id, 'idle', dt]); };
  if (spec.afterWar) d.afterWar = () => { log.push([d.id, 'afterWar']); };
  d.avatar = Z => { log.push([d.id, 'avatar']); Z.marks.push(d.id); };
  if (spec.bounds !== undefined) d.bounds = () => { log.push([d.id, 'bounds']); return clone(spec.bounds); };
  if (spec.pl) d.pl = { ...spec.pl };
  if (spec.firstPerson !== undefined) d.firstPerson = () => spec.firstPerson;
  if (spec.base) {
    const b = spec.base;
    d.baseSlot = b.slot; if (b.startSpot) d.startSpot = b.startSpot;
    d.spawnAt = (sp, mode) => { log.push([d.id, 'spawnAt', clone(sp), mode]); if (d.fault === 'spawn-before') throw Error('preparation failed'); d.out = true; if (d.fault === 'spawn-after') throw Error('spawn HUD failed'); };
    if (b.parkAt !== false) d.parkAt = sp => { log.push([d.id, 'parkAt', clone(sp)]); if (d.fault === 'park-throw') throw Error('tow unavailable'); d.out = false; };
    if (b.lineUp) d.lineUp = () => { log.push([d.id, 'lineUp']); };
    if (b.defaultMode) d.defaultMode = () => b.defaultMode;
    if (b.sortie) d.sortie = { ...b.sortie };
    if (b.crew) d.crew = true;
    if (b.flying !== undefined) d.flying = () => b.flying;
  }
  return d;
}

// ------------------------------------------------------------------------------------------------ the script runner
function run(name, ops, { G = {}, base = null } = {}) {
  const log = [], Z = { marks: [] }, specs = {};
  const crafts = createCraftHost({ G, Z, say: (t, s) => log.push(['say', t, s]) });
  let switchFault = '';
  crafts.onSwitch = (from, to) => { log.push(['onSwitch', from ? from.id : null, to.id]); if (switchFault) throw Error('late camera HUD failed'); };
  const L = base ? { name: 'WESTGATE', x: 10, z: -20, fault: '', spot: (slot, which) => { log.push(['spot', slot === undefined ? '(undefined)' : slot, which]); return L.fault === 'missing-slot' || (L.fault === 'missing-park' && which === 'park') ? null : { x: slot === 'sr71' ? 40 : 30, y: 0, z: which === 'park' ? 5 : -5, yaw: 0.5 }; } } : null;
  const ops0 = base ? createBaseOps({ AIRBASE: L, crafts, params: base.params ? new Set(base.params) : undefined }) : null;
  const steps = [];
  for (const op of ops) {
    log.length = 0; Z.marks.length = 0;
    let out, threw = null;
    try {
      const [k, ...a] = op;
      if (k === 'register') { specs[a[0].id] = a[0]; const d = fake(a[0], log); crafts.register(d); out = Object.fromEntries(['kind', 'seats'].map(f => [f, clone(d[f])])); }
      else if (k === 'registerBad') { out = crafts.register(a[0] === null ? null : { id: a[0] }) && 'registered'; }
      else if (k === 'unregister') out = crafts.unregister(crafts.get(a[0]));
      else if (k === 'get') out = crafts.get(a[0]) ? crafts.get(a[0]).id : null;
      else if (k === 'control') out = a[2] === undefined ? crafts.control(a[0], a[1]) : crafts.control(a[0], a[1], a[2]);
      else if (k === 'setActive') { crafts.setActive(a[0], a[1]); out = null; }
      else if (k === 'toWorld') { const d = crafts.get(a[0]); out = clone(crafts.toWorld(d, a[1])); }
      else if (k === 'nearestDoor') { const r = crafts.nearestDoor(a[0], a[1], a[2], a[3], a[4] ? crafts.get(a[4]) : null); out = r ? { id: r.def.id, seat: r.seat, d: r.d } : null; }
      else if (k === 'seatName') out = crafts.seatName(crafts.get(a[0]), a[1]);
      else if (k === 'cycleSeat') out = crafts.cycleSeat(a[0]);
      else if (k === 'update') { crafts.mouse.dx = 3; crafts.update(a[0], 'input'); out = [crafts.mouse.dx, crafts.mouse.dy]; }
      else if (k === 'afterWar') { crafts.afterWar(); out = null; }
      else if (k === 'bounds') out = clone(crafts.bounds(a[0] ? crafts.get(a[0]) : null)).map(b => ({ ...b, def: undefined }));
      else if (k === 'render') { const seen = []; for (const d of crafts.defs) seen.push([d.id, d === crafts.active && d.firstPerson()]); out = seen; }
      else if (k === 'pl') { const P = crafts.PL; out = { alive: P.alive, landed: P.landed, inCave: P.inCave, hitR: P.hitR, sight: P.sight, sources: clone(P.sources), detect: P.detect, capTime: P.capTime, kind: P.kind, craft: P.craft }; }
      else if (k === 'set') { const d = crafts.get(a[0]); if (a[1] === 'present') d.out = a[2]; else if (a[1] === 'frame') d.frameAt = a[2]; else if (a[1] === 'fault') d.fault = a[2]; out = null; }
      else if (k === 'switchFault') { switchFault = a[0]; out = null; }
      else if (k === 'layoutFault') { L.fault = a[0]; out = null; }
      else if (k === 'attach') { specs[a[0].id] = a[0]; ops0.attach(fake(a[0], log)); out = null; }
      else if (k === 'deploy') out = a[1] === undefined ? ops0.deploy(a[0]) : ops0.deploy(a[0], a[1]);
      else if (k === 'status') out = ops0.status(a[0]);
      else throw Error('unknown op ' + k);
    } catch (e) { threw = String(e.message); }
    steps.push({ op: clone(op), out: out === undefined ? '(undefined)' : clone(out), threw, log: clone(log),
      after: { active: crafts.active ? crafts.active.id : null, seat: crafts.seat, craft: G.craft === undefined ? null : G.craft, marks: [...Z.marks], present: Object.fromEntries(crafts.defs.map(d => [d.id, d.present()])) } });
  }
  cases.push({ name, input: { base: base || null }, steps });
}

// ------------------------------------------------------------------------------------------------ the host
const heli = { id: 'heli', label: 'UH-1H', present: true, frame: { x: 100, y: 2, z: 50, yaw: 0.3 }, enter: true, idle: true, afterWar: true, bounds: { x: 100, z: 50, yaw: 0.3, hl: 7, hw: 1.5, y0: 0, y1: 4 },
  seats: [{ id: 'pilot', label: 'PILOT', role: 'driver', doors: [[-1.2, -0.6, -1.4], [1.2, -0.6, -1.4]] }, { id: 'gunner', label: 'DOOR GUNNER', role: 'gunner', door: [1.4, -0.4, 0.6], reach: 1.5 }],
  pl: { alive: true, landed: false, hitR: 3, sight: 0 }, firstPerson: true };
const jet = { id: 'jet', label: 'HORNET', present: true, frame: { x: 110, y: 2.2, z: 48, yaw: -1.1 }, enter: true, idle: true, afterWar: true, bounds: null, firstPerson: false,
  seats: [{ id: 'pilot', label: 'PILOT', role: 'driver', door: [-1.7, -0.9, -3.2], exit: [-2.3, -1.92, -3.4], reach: 2.4 }],
  pl: { alive: true, inCave: false, landed: false, hitR: 4.5, sight: 220, sources: [{ x: 1, z: 2, r: 320 }] } };
const tomcat = { id: 'tomcat', label: 'TOMCAT', present: true, frame: { x: 95, y: 2.5, z: 60, yaw: 2.0 }, enter: true, setSeat: { 0: true, 1: true },
  seats: [{ id: 'pilot', label: 'PILOT', role: 'driver', door: [-1.3, -1.3, -5.4], reach: 2.6 }, { id: 'rio', label: 'RIO', role: 'crew', door: [-1.3, -1.3, -4.2], reach: 2.6 }],
  bounds: [{ x: 95, z: 60, yaw: 2, hl: 9.6, hw: 1.7, y0: 0, y1: 5 }, { x: 96, z: 61, yaw: 2, hl: 1, hw: 1, y0: 0, y1: 1 }], pl: { detect: 0.5, capTime: 9, sources: null } };
const sr71 = { id: 'sr71', label: 'SR-71A BLACKBIRD', present: true, frame: { x: 90, y: 2, z: 45, yaw: 0 }, enter: true, setSeat: { 0: true, 1: false, 2: 'void' },
  seats: [{ id: 'pilot', label: 'PILOT', role: 'driver', door: [-1.4, 0, -15.2], reach: 3 }, { id: 'rso', label: 'RSO', role: 'crew', door: [-1.4, 0, -13.2], reach: 3 }, { id: 'x', label: '', role: 'crew', door: [0, 0, 0], locked: true }] };
const foot = { id: 'foot', label: 'ON FOOT', kind: 'foot', present: true, frame: { x: 100, y: 1, z: 50, yaw: 0 }, enter: null, seats: [{ id: 'me', label: 'YOU', role: 'driver', door: [0, 0, 0] }] };
const car = { id: 'car', label: 'M151', kind: 'ground', present: false, frame: { x: 100, y: 1, z: 49, yaw: 0 }, enter: false, seats: [{ id: 'driver', label: 'DRIVER', role: 'driver', door: [0, 0, 0], reach: 0 }] };
const bare = { id: 'bare', present: false, enter: null, frame: undefined };
const lock = { id: 'lock', label: 'LOCKED', present: true, frame: { x: 0, y: 0, z: 0, yaw: 0 }, enter: true, setSeat: { 0: false, 1: false }, seats: [{ id: 'a', label: 'A', door: [0, 0, 0] }, { id: 'b', label: 'B', locked: true, door: [0, 0, 1] }] };
run('the host', [
  ['register', heli], ['register', jet], ['register', tomcat], ['register', sr71], ['register', foot], ['register', car], ['register', bare], ['register', lock],
  ['registerBad', 'jet'], ['registerBad', ''], ['registerBad', null], ['get', 'jet'], ['get', 'nope'],
  ['pl'], ['render'], ['update', 0.02], ['afterWar'], ['cycleSeat', 1],
  ['setActive', 'heli', 0], ['pl'], ['render'],
  ['control', 'jet', 0, 'command'], ['control', 'jet', 0], ['control', 'nope', 0], ['control', 'car', 0, 'foot'],
  ['set', 'tomcat', 'fault', 'enter-throw'], ['control', 'tomcat', 1, 'foot'], ['set', 'tomcat', 'fault', ''],
  ['set', 'jet', 'fault', 'exit-throw'], ['control', 'tomcat', 1, 'foot'], ['set', 'jet', 'fault', ''],
  ['switchFault', 'throw'], ['control', 'heli', 1, 'swap'], ['switchFault', ''],
  ['control', 'tomcat', 0, 'spawn'], ['pl'], ['render'],
  ['cycleSeat', 1], ['cycleSeat', 1], ['cycleSeat', -1],
  ['control', 'sr71', 0], ['cycleSeat', 1], ['cycleSeat', -1], ['cycleSeat', 1],
  ['control', 'lock', 0], ['cycleSeat', 1], ['control', 'jet', 0], ['cycleSeat', 1], ['control', 'bare', 0, 'swap'], ['cycleSeat', 1],
  ['setActive', 'nope', 2], ['pl'], ['cycleSeat', 1], ['update', 0.016],
  ['setActive', 'heli', 1], ['update', 0.016], ['afterWar'], ['bounds', null], ['bounds', 'heli'], ['bounds', 'tomcat'],
  ['set', 'jet', 'present', false], ['update', 0.033], ['set', 'jet', 'present', true],
  ['toWorld', 'heli', [1, 2, 3]], ['toWorld', 'jet', [-1.7, -0.9, -3.2]], ['toWorld', 'bare', [0, 0, 0]], ['set', 'car', 'frame', null],
  ['seatName', 'heli', 1], ['seatName', 'heli', 5], ['seatName', 'sr71', 2],
  ...[[100, 1, 50], [98.8, 1.4, 48.6], [101.2, 1.4, 48.6], [101.6, 1.6, 50.6], [101.6, 3.3, 50.6], [101.6, 0.3, 50.6], [110, 1.3, 48], [107.8, 1.3, 46.2],
    [95, 1.2, 60], [93.4, 1.2, 55.7], [90, 2, 30], [88.6, 2, 29.8], [100, 1, 49], [0, 0, 0], [0, 0, 1], [500, 0, 500]].map(p => ['nearestDoor', ...p]),
  ['nearestDoor', 100, 1, 50, 10], ['nearestDoor', 100, 1, 50, 10, 'heli'], ['nearestDoor', 110, 1.3, 48, 0.5], ['nearestDoor', 110, 1.3, 48, 50, 'jet'],
  ['set', 'car', 'present', true], ['nearestDoor', 100, 1, 49], ['set', 'car', 'frame', { x: 100, y: 1, z: 49, yaw: 0 }], ['nearestDoor', 100, 1, 49],
  ['unregister', 'heli'], ['setActive', 'jet', 0], ['unregister', 'jet'], ['unregister', 'heli'], ['get', 'heli'], ['update', 0.02], ['bounds', null], ['pl'],
]);

// ------------------------------------------------------------------------------------------------ the base (basedeploybench's fixture)
const baseHeli = { id: 'heli', present: true, enter: null, frame: undefined };
const baseAc = (type, o = {}) => ({ id: type, label: type.toUpperCase(), present: false, frame: { x: 300, y: 0, z: 400, yaw: 0 }, enter: true,
  base: { slot: type, startSpot: type === 'sr71' ? 'park' : undefined, sortie: { onBase: true }, ...o } });
for (const type of ['c130', 'sr71']) {
  for (const fault of ['', 'missing-slot', 'missing-park', 'control-false', 'spawn-before', 'spawn-after', 'enter-throw', 'exit-throw', 'switch-throw', 'park-throw']) {
    const ops = [['register', baseHeli], ['setActive', 'heli', 0], ['attach', baseAc('c130')], ['attach', baseAc('sr71')], ['status', type]];
    if (fault === 'missing-slot' || fault === 'missing-park') ops.push(['layoutFault', fault]);
    else if (fault === 'exit-throw') ops.push(['set', 'heli', 'fault', fault]);
    else if (fault === 'switch-throw') ops.push(['switchFault', 'throw']);
    else if (fault) ops.push(['set', type, 'fault', fault]);
    ops.push(['deploy', type], ['status', type], ['deploy', type], ['status', type]);
    ops.push(['layoutFault', ''], ['set', 'heli', 'fault', ''], ['switchFault', ''], ['set', type, 'fault', ''], ['setActive', 'heli', 0], ['deploy', type], ['status', type], ['deploy', 'nope'], ['status', 'nope']);
    run(`base ${type} ${fault || 'no fault'}`, ops, { base: {} });
  }
}
run('base modes and status', [
  ['register', baseHeli], ['setActive', 'heli', 0],
  ['attach', baseAc('c130', { lineUp: true, crew: false, flying: true, sortie: { onBase: false } })], ['attach', baseAc('sr71', { defaultMode: 'cold', parkAt: false })],
  ['deploy', 'c130', 'runway'], ['status', 'c130'], ['set', 'c130', 'frame', { x: 2010, y: 0, z: -1520, yaw: 0 }], ['status', 'c130'],
  ['setActive', 'heli', 0], ['set', 'c130', 'present', false], ['deploy', 'c130', 'cold'], ['setActive', 'heli', 0], ['set', 'c130', 'present', false], ['deploy', 'c130'],
  ['deploy', 'sr71'], ['deploy', 'sr71', 'runway'], ['status', 'sr71'], ['deploy', 'tomcat'], ['deploy', 'sr71x'],
], { base: { params: ['cold'] } });
run('base status lines', [
  ['register', baseHeli], ['setActive', 'heli', 0],
  ['attach', baseAc('c130', { crew: true })], ['attach', baseAc('sr71', { sortie: null, flying: false })], ['register', { id: 'loose', present: true, enter: true, frame: { x: 0, y: 0, z: 0, yaw: 0 } }],
  ['set', 'c130', 'present', true], ['status', 'c130'], ['set', 'sr71', 'present', true], ['status', 'sr71'], ['set', 'sr71', 'frame', { x: 10, y: 0, z: 1480, yaw: 0 }], ['status', 'sr71'],
], { base: {} });

report([writeGolden('air/craft.json', { module: 'craft.js createCraftHost + units/air/basecraft.js createBaseOps', seed: 0, cases })]);
