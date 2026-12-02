// node --test native/tools/arena-view/test/*.test.mjs : the viewer's reading of the feed (the end-to-end check against the
// session is check.mjs; findings/native-arena-view.md "The linked claim").
import assert from 'node:assert/strict';
import test from 'node:test';
import { canon, classify, flowText, fold, leaves, parse } from '../feed.mjs';

const FULL = `# wall_us: 1
v: 0
seq: 27000
t: 75.000
kind: full
ack: {seq: 26988, ok: true}
task: {dest: pad-9, brg_deg: 36, dist_m: 1180, score: -175, state: running}
head: {yaw_deg: -4, pitch_deg: -9}
hud: {state: flying, fuel_pct: 99, vs_fpm: 0, assist: true, msg: "STAB ASSIST: ON"}
view:
  - {id: isl-4, brg_deg: 16, el_deg: 0, rng_m: [1200, 100], w_deg: 24}
  - {id: pad-9, brg_deg: -4.0, el_deg: -10.0, rng_m: [88, 9]}
sound: {rotor: normal, turbine: running, cues: [click]}
controls: {cyclic: [-0.01, -0.27], collective: 0.46, pedal: -0.06}
`;
const DELTA = `v: 0
seq: 27012
base: 27000
t: 75.033
kind: delta
hud: {vs_fpm: 100}
view:
  - {id: pad-9, brg_deg: -3.5, el_deg: -10.5, rng_m: [86, 9]}
gone: [hud.msg, view.isl-4]
`;

test('a frame is read with every scalar as printed', () => {
  const f = parse(FULL);
  assert.equal(f.view[1].brg_deg, '-4.0');
  assert.equal(f.hud.msg, '"STAB ASSIST: ON"');
  assert.deepEqual(f.controls.cyclic, ['-0.01', '-0.27']);
  assert.equal(flowText(f.head), '{yaw_deg: -4, pitch_deg: -9}');
});

test('a delta folds onto its base; a wrong base is refused', () => {
  const s1 = fold(null, parse(FULL));
  const s2 = fold(s1, parse(DELTA));
  assert.equal(s2.hud.vs_fpm, '100');
  assert.equal(s2.hud.msg, undefined);
  assert.deepEqual(s2.view.map((x) => x.id), ['pad-9']);
  assert.equal(s2.view[0].brg_deg, '-3.5');
  assert.equal(s2.ack, undefined);
  assert.equal(fold(s2, parse(DELTA)), null, 'base 27000 is not the frame held (27012)');
  assert.equal(fold(null, parse(DELTA)), null);
});

test('canon leaves out the header and the cues, sorts keys and ids', () => {
  const c = canon(parse(FULL));
  assert.ok(!c.includes('seq') && !c.includes('cues') && !c.includes('ack'));
  assert.ok(c.startsWith('{controls:{collective:0.46,cyclic:[-0.01,-0.27],pedal:-0.06},head:'));
  assert.ok(c.indexOf('id:isl-4') < c.indexOf('id:pad-9'));
});

test('leaves name things by id; documents are classified by their # doc: line', () => {
  const l = leaves(parse(FULL));
  assert.equal(l['view.pad-9.rng_m'], '[88, 9]');
  assert.equal(l['hud.vs_fpm'], '0');
  const a = classify('# doc: action\n# tick: 42\n{seq: 40, set: {collective: 0.5}}\n');
  assert.equal(a.kind, 'action');
  assert.equal(a.meta.tick, '42');
  assert.equal(a.body.set.collective, '0.5');
  assert.equal(classify(FULL).kind, 'frame');
  assert.equal(classify('v: 0\nkind: brief\n').kind, 'brief');
});
