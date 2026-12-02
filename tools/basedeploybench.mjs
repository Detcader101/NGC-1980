#!/usr/bin/env node
// Actual board, base host, craft handoff and radio transactions. Only DOM, aircraft bodies and HUD are fixtures.
import assert from 'node:assert/strict';
import { register } from 'node:module';
import { pathToFileURL } from 'node:url';
register('data:text/javascript,' + encodeURIComponent(`export async function resolve(s,c,n) {
  if(s==='three')return {url:${JSON.stringify(pathToFileURL(new URL('../game/vendor/three.module.min.js', import.meta.url).pathname).href)},shortCircuit:true};
  return n(s,c);
}`));
globalThis.location = { search: '' };
globalThis.document = {
  head: { appendChild() {} }, getElementById: () => null,
  createElement: () => ({ addEventListener() {}, classList: { add() {}, remove() {} } }),
};
const [{ createCommander }, { createFleet }, { createBaseOps }, { createCraftHost }, { createBaseStation }, { createCommandNet }] = await Promise.all([
  import('../game/js/units/commander/board.js'), import('../game/js/units/commander/fleet.js'),
  import('../game/js/units/air/basecraft.js'), import('../game/js/craft.js'),
  import('../game/js/voice/basestation.js'), import('../game/js/voice/commandnet.js'),
]);
let checks = 0;
function test(label, fn) { fn(); checks++; console.log('PASS ' + label); }
function fixture(id = 'sr71', reserve = 0) {
  const fleet = createFleet(), store = { mat: 1000 }, G = {}, Z = { pos: {}, vel: {} };
  fleet.n[id] = reserve;
  const crafts = createCraftHost({ G, Z });
  let fault = '', spawnCalls = 0, parkCalls = 0, exits = 0, picked = 0;
  const previous = crafts.register({ id: 'heli', present: () => true, exit() { if (fault === 'exit-throw') throw Error('exit HUD failed'); exits++; } });
  crafts.setActive('heli');
  crafts.onSwitch = () => { if (fault === 'switch-throw') throw Error('late camera HUD failed'); };
  const L = { name: 'WESTGATE', x: 0, z: 0, spot: (_id, mode) => fault === 'missing-slot' || fault === 'missing-park' && mode === 'park' ? null : { x: 0, y: 0, z: 0, yaw: 0 } };
  const baseOps = createBaseOps({ AIRBASE: L, crafts });
  for (const type of ['c130', 'sr71']) baseOps.attach({
    id: type, label: type.toUpperCase(), baseSlot: type, startSpot: type === 'sr71' ? 'park' : 'ramp', out: false,
    present() { return this.out; },
    spawnAt() { spawnCalls++; if (fault === 'spawn-before') throw Error('preparation failed'); this.out = true; if (fault === 'spawn-after') throw Error('spawn HUD failed'); },
    parkAt() { parkCalls++; if (fault === 'park-throw') throw Error('tow unavailable'); this.out = false; },
    enter() { if (fault === 'enter-throw') throw Error('entry HUD failed'); return fault !== 'control-false' && fault !== 'park-throw'; },
    frame: () => ({ x: 0, y: 0, z: 0 }), sortie: { onBase: true },
  });
  parkCalls = 0;
  // These are main.js's live base roster closures, including dynamic definition lookups.
  const roster = ['c130', 'sr71'].map(type => ({
    id: type, label: fleet.type(type).label,
    out: () => !!baseOps.defs[type]?.present(), active: () => !!baseOps.defs[type] && crafts.active === baseOps.defs[type] && baseOps.defs[type].present(),
    status: () => baseOps.status(type), can: () => baseOps.defs[type] ? '' : 'NOT ON THE BASE YET',
    deploy: () => baseOps.deploy(type), switchTo: () => baseOps.deploy(type),
  }));
  const commander = createCommander({
    fleet, store, roster, hud: { appendChild() {} }, gate: () => '', say() {},
    feed() { if (fault === 'feed-throw') throw Error('board HUD failed'); },
    picked() { picked++; if (fault === 'picked-throw') throw Error('panel close failed'); },
    here: () => ({ x: 0, z: 0 }), bases: () => [{ key: 'airbase', kind: 'airbase', name: L.name, x: 0, z: 0 }], mat: () => store.mat,
  });
  const station = createBaseStation({ baseOps, fleet, roster, store, gate: () => '', deploy: type => commander.deploy(type) });
  const net = createCommandNet({ war: {}, roster: [], islands: [], allowed: () => true, voices: { speak() {} }, operations: { targets: () => [station()] } });
  const call = body => net.receive([{ transcript: `WESTGATE, this is Command. ${body}. Over.`, confidence: 1 }]);
  const request = () => call(`Request ${id === 'c130' ? 'C-130' : 'SR-71'} sortie from WESTGATE`);
  const snapshot = () => ({ mat: store.mat, n: { ...fleet.n }, bought: { ...fleet.bought }, log: fleet.log.slice() });
  return { id, fleet, store, crafts, previous, baseOps, def: baseOps.defs[id], commander, net, call, request, snapshot,
    set fault(v) { fault = v; }, get spawnCalls() { return spawnCalls; }, get parkCalls() { return parkCalls; }, get exits() { return exits; }, get picked() { return picked; } };
}

for (const id of ['c130', 'sr71']) for (const reserve of [0, 1]) {
  for (const fault of ['missing-slot', 'control-false', 'spawn-before', 'spawn-after', 'enter-throw', 'exit-throw']) {
    test(`${id} reserve ${reserve}: ${fault} restores resources and leaves no extra airframe`, () => {
      const f = fixture(id, reserve);
      // Exercise rollback even when buy/take push older log entries past the ledger's cap.
      for (let i = 0; i < 80; i++) f.fleet.log.push({ e: 'fixture', id: 'heli', i });
      const before = f.snapshot();
      assert.ok(f.request().pending); assert.deepEqual(f.snapshot(), before); assert.equal(f.spawnCalls, 0);
      f.fault = fault;
      assert.equal(f.call('Correct').ok, false); assert.deepEqual(f.snapshot(), before);
      assert.equal(f.def.present(), false); assert.equal(f.crafts.active, f.previous); assert.equal(f.net.tasks[0].state, 'failed');
      assert.equal(f.call('Correct').ok, false); assert.deepEqual(f.snapshot(), before);
    });
  }
  test(`${id} reserve ${reserve}: successful readback deploys and charges exactly once`, () => {
    const f = fixture(id, reserve); assert.ok(f.request().pending); assert.ok(f.call('Correct').ok);
    assert.equal(f.spawnCalls, 1); assert.equal(f.parkCalls, 0); assert.equal(f.exits, 1); assert.equal(f.picked, 1);
    assert.equal(f.crafts.active, f.def); assert.equal(f.def.present(), true); assert.equal(f.fleet.n[id], 0);
    assert.equal(f.store.mat, 1000 - (reserve ? 0 : f.fleet.type(id).cost)); assert.equal(f.fleet.bought[id], reserve ? 0 : 1);
    const after = f.snapshot(); assert.equal(f.call('Correct').ok, false); assert.equal(f.request().ok, false); assert.deepEqual(f.snapshot(), after);
  });
}

test('A missing rollback parking slot refuses before spawning', () => {
  const f = fixture('c130'), before = f.snapshot(); f.fault = 'missing-park';
  f.request(); assert.equal(f.call('Correct').ok, false); assert.equal(f.spawnCalls, 0); assert.deepEqual(f.snapshot(), before);
});
for (const fault of ['switch-throw', 'feed-throw', 'picked-throw']) test(`${fault} after handoff preserves a successful sortie and its charge`, () => {
  const f = fixture(); f.fault = fault; f.commander.isOpen = true;
  const warn = console.warn, warnings = []; console.warn = (...args) => warnings.push(args);
  try {
    f.request(); assert.ok(f.call('Correct').ok); assert.equal(f.net.tasks[0].state, 'complete');
    assert.equal(f.crafts.active, f.def); assert.equal(f.def.present(), true); assert.equal(f.parkCalls, 0);
    assert.equal(f.fleet.n.sr71, 0); assert.equal(f.store.mat, 600); assert.equal(f.fleet.bought.sr71, 1);
    assert.equal(f.commander.isOpen, false); assert.equal(f.exits, 1); assert.equal(f.picked, 1);
    if (fault !== 'switch-throw') assert.ok(warnings.length, 'failed notification remains diagnosable');
  } finally { console.warn = warn; }
});
test('Returning to an existing aircraft never respawns or consumes another reserve', () => {
  const f = fixture(); f.request(); f.call('Correct'); const after = f.snapshot();
  f.crafts.setActive('heli'); assert.ok(f.commander.deploy('sr71')); assert.equal(f.crafts.active, f.def);
  assert.equal(f.spawnCalls, 1); assert.equal(f.parkCalls, 0); assert.deepEqual(f.snapshot(), after);
  assert.equal(f.commander.deploy('sr71'), false); assert.deepEqual(f.snapshot(), after);
});
for (const fault of ['control-false', 'enter-throw', 'switch-throw']) test(`Existing-aircraft ${fault} keeps its frame and accounting`, () => {
  const f = fixture(); f.request(); f.call('Correct'); f.crafts.setActive('heli'); f.fault = fault;
  const after = f.snapshot(), ok = f.commander.deploy('sr71');
  assert.equal(ok, fault === 'switch-throw'); assert.equal(f.def.present(), true); assert.equal(f.parkCalls, 0); assert.equal(f.spawnCalls, 1);
  assert.equal(f.crafts.active, fault === 'switch-throw' ? f.def : f.previous); assert.deepEqual(f.snapshot(), after);
});
test('Failed towing cannot refund a reserve while the spawned aircraft remains live', () => {
  const f = fixture(); f.fault = 'park-throw'; f.request(); assert.equal(f.call('Correct').ok, false);
  assert.equal(f.def.present(), true); assert.equal(f.crafts.active, f.previous);
  assert.equal(f.fleet.n.sr71, 0); assert.equal(f.store.mat, 600); assert.equal(f.fleet.bought.sr71, 1);
  f.fault = ''; assert.ok(f.commander.deploy('sr71')); assert.equal(f.crafts.active, f.def); assert.equal(f.spawnCalls, 1);
});
test('Rollback preserves another unit returned and unrelated materiel credited by a callback', () => {
  const f = fixture(), marines = f.fleet.n.marine;
  f.def.spawnAt = () => { f.fleet.give('marine'); f.store.mat += 7; throw Error('spawn refused'); };
  f.request(); assert.equal(f.call('Correct').ok, false);
  assert.equal(f.store.mat, 1007); assert.equal(f.fleet.n.sr71, 0); assert.equal(f.fleet.bought.sr71, 0);
  assert.equal(f.fleet.n.marine, marines + 1); assert.deepEqual(f.fleet.log, [{ e: 'give', id: 'marine' }]);
});

for (const created of [false, true]) test(`Motor-pool additional spawn ${created ? 'left live' : 'refused'} accounts for only the new vehicle`, () => {
  const fleet = createFleet(), store = { mat: 100 }; fleet.n.m151 = 0;
  let count = 1;
  const row = { id: 'm151', label: 'M151', multi: true, out: () => count > 0, outCount: () => count,
    active: () => true, status: () => '', can: () => '', deploy() { if (created) count++; throw Error('vehicle adapter refused'); } };
  const C = createCommander({ fleet, store, roster: [row], hud: { appendChild() {} }, say() {}, feed() {},
    here: () => ({ x: 0, z: 0 }), bases: () => [{ key: 'ship', kind: 'ship', name: 'ALBATROSS', x: 0, z: 0 }], mat: () => store.mat });
  assert.equal(C.deploy('m151', 'ship', true), false);
  assert.equal(count, created ? 2 : 1); assert.equal(store.mat, created ? 90 : 100);
  assert.equal(fleet.n.m151, 0); assert.equal(fleet.bought.m151, created ? 1 : 0);
});
console.log(`${checks}/${checks} production deployment transaction checks passed`);
