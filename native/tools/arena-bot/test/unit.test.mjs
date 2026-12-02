// The package's own tests: no key, no network (the flight test starts the session's server on localhost).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse, fold, num, flowText, docText, tokensLowerBound, feedText, stampOf } from '../src/feedtext.mjs';
import { readDecision, documentOf, closed, hasPreamble } from '../src/action.mjs';
import { InnerLoop } from '../src/inner.mjs';
import { costOf, worstCase, Ledger, readKey, PRICES, CAPS } from '../src/ledger.mjs';
import { fixedPrefix, briefBlock, systemBlocks, userMessage } from '../src/prompt.mjs';
import { MockPilot } from '../src/mock.mjs';
import { recordDelays } from '../src/run.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const FULL = fs.readFileSync(path.join(here, 'frame-full.yaml'), 'utf8');
const BRIEF = fs.readFileSync(path.join(here, 'brief-s0.yaml'), 'utf8');

// the frame printed in findings/native-arena.md "Frames as they are" (937 bytes, 441 tokens by yaml::tokens)
const FINDINGS_FULL = `v: 0
seq: 27000
t: 75.000
kind: full
ack: {seq: 26988, ok: true}
task: {dest: pad-9, brg_deg: 36, dist_m: 1180, score: -175, state: running}
head: {yaw_deg: -4, pitch_deg: -9}
hud: {state: flying, fuel_pct: 99, nr_pct: 100, tq_psi: 41, n1_pct: 97, egt_c: 570, spd_kt: 10, vs_fpm: 0, agl_m: 13, hdg_deg: 40, coll_pct: 46, assist: true}
panel: {ias_kt: 10, att_deg: [3, -1], alt_ft: 80, turn_dps: -1.5, slip: -0.1, vsi_fpm: 50, n2_rpm: 6600}
view:
  - {id: isl-4, brg_deg: 16, el_deg: 0, rng_m: [1200, 100], w_deg: 24}
  - {id: pad-4, brg_deg: 17, el_deg: 0, rng_m: [1200, 400]}
  - {id: pad-9, brg_deg: -4.0, el_deg: -10.0, rng_m: [88, 9]}
  - {id: isl-10, brg_deg: 13, el_deg: 3, rng_m: [2000, 200], w_deg: 6}
  - {id: isl-11, brg_deg: -34, el_deg: 1, rng_m: [1400, 100], w_deg: 7}
ground: {drift_fwd_kt: 10, drift_right_kt: -1}
sound: {rotor: normal, turbine: running}
controls: {cyclic: [-0.01, -0.27], collective: 0.46, pedal: -0.06}
`;

test('reads the feed as the crate writes it', () => {
  const f = parse(FINDINGS_FULL);
  assert.equal(f.seq, 27000);
  assert.equal(f.hud.state, 'flying');
  assert.equal(f.hud.assist, true);
  assert.deepEqual(f.view[2], { id: 'pad-9', brg_deg: -4, el_deg: -10, rng_m: [88, 9] });
  assert.deepEqual(f.controls.cyclic, [-0.01, -0.27]);
  const b = parse(BRIEF);
  assert.equal(b.kind, 'brief');
  assert.match(b.goal, /pad-9/);
  assert.deepEqual(b.limits.nr_pct, [90.7, 104.6]);
  assert.equal(parse(FULL).hud.hint, 'OVERTORQUE  -  50 PSI IS THE LIMIT');
  assert.throws(() => parse('a: &x 1\n'));
  assert.throws(() => parse('a: 1\na: 2\n'));
});

test('the token estimate is the crate\'s (yaml::tokens: 441 for the findings\' full frame)', () => {
  assert.equal(Buffer.byteLength(FINDINGS_FULL), 937);
  assert.equal(tokensLowerBound(FINDINGS_FULL), 441);
});

test('folds deltas as feed.rs fold does', () => {
  let st = fold(null, parse(FINDINGS_FULL));
  assert.equal(fold(null, parse('v: 0\nseq: 2\nbase: 1\nkind: delta\n')), null);
  const d = parse('v: 0\nseq: 27012\nbase: 27000\nt: 75.033\nkind: delta\nhud: {vs_fpm: 100}\nview:\n  - {id: pad-9, brg_deg: -3.5, el_deg: -11.0, rng_m: [80, 8]}\n  - {id: pad-77, brg_deg: 1, el_deg: 0, rng_m: [900, 100]}\ngone: [view.isl-4, ground]\n');
  st = fold(st, d);
  assert.equal(st.seq, 27012);
  assert.equal(st.hud.vs_fpm, 100);
  assert.equal(st.hud.agl_m, 13);
  assert.equal(st.view.find((x) => x.id === 'pad-9').brg_deg, -3.5);
  assert.ok(st.view.find((x) => x.id === 'pad-77'));
  assert.ok(!st.view.find((x) => x.id === 'isl-4'));
  assert.equal(st.ground, undefined);
  assert.equal(st.ack, undefined);
  assert.equal(st.base, undefined);
  assert.equal(fold(st, parse('v: 0\nseq: 3\nbase: 999\nkind: delta\n')), null);
});

test('numbers and documents as actions print them', () => {
  assert.equal(num(30, 0), '30');
  assert.equal(num(-0.0001, 0), '0');
  assert.equal(num(-0.0001), '0');
  assert.equal(num(0.5), '0.5');
  assert.equal(num(27000), '27000');
  assert.equal(num(-12.25, 1), '-12.3');
  assert.equal(num(100, 2), '100');
  assert.equal(flowText({ cyclic: [0.1, -0.25], collective: 0.43 }), '{cyclic: [0.1, -0.25], collective: 0.43}');
  assert.equal(docText({ seq: 12, resync: true }), 'seq: 12\nresync: true\n');
  assert.equal(stampOf('# wall_us: 1234\nv: 0\n'), 1234);
  assert.equal(feedText('# wall_us: 1234\nv: 0\n'), 'v: 0\n');
});

test('reads a decision strictly', () => {
  assert.deepEqual(readDecision('hold: {gs_kt: 20, trk_rel_deg: -5, agl_m: 15}\nhead: {yaw_deg: -5, pitch_deg: -12}\n...\n', true),
    { hold: { agl_m: 15, gs_kt: 20, trk_rel_deg: -5 }, head: { yaw_deg: -5, pitch_deg: -12 } });
  assert.deepEqual(readDecision('```yaml\nset: {collective: 0.5}\n...\n```', false), { set: { collective: 0.5 } });
  assert.deepEqual(readDecision('press: [sas_on]\n...\nset: {collective: 1}\n', false), { press: ['sas_on'] });
  for (const [t, why] of [
    ['hold: {gs_kt: 20}\n', 'unknown key'], ['set: {collective: 1.2}\n', 'outside'], ['press: [rockets]\n', 'unknown button'],
    ['set: {cyclic: [0.1]}\n', '[x, y]'], ['hold: {gs_kt: -1}\n', 'outside'], ['hold: {vs_fpm: 1, agl_m: 2}\n', 'both'],
    ['hold: {fly_to: pad-9}\n', 'unknown key'], ['seq: 5\n', 'unknown key'], ['head: {yaw_deg: left}\n', 'not a number'],
  ]) {
    const inner = !t.startsWith('hold: {gs_kt: 20}');
    assert.throws(() => readDecision(t, inner), (e) => e.message.includes(why), t);
  }
  assert.ok(closed('set: {}\n...'));
  assert.ok(!closed('set: {}\n..'));
  assert.equal(documentOf('a: 1\n...\nmore\n'), 'a: 1\n');
  // a comment line opens the document; a prose preamble before it is dropped and counted, nothing inside is forgiven
  assert.deepEqual(readDecision('# over the pad\nhold: {gs_kt: 0, vs_fpm: -150}\n...', true), { hold: { gs_kt: 0, vs_fpm: -150 } });
  assert.deepEqual(readDecision('The rotor is up, so I lift.\n\nhold: {vs_fpm: 300}\n...', true), { hold: { vs_fpm: 300 } });
  assert.ok(hasPreamble('The rotor is up.\nhold: {vs_fpm: 300}\n...') && !hasPreamble('# up\nhold: {vs_fpm: 300}\n...'));
  assert.throws(() => readDecision('hold: {gs_kt: 0}, then descend.\n...', true));
});

test('the inner loop holds, releases and passes through', () => {
  const il = new InnerLoop();
  const st = parse(FINDINGS_FULL);
  let a = il.step(st);
  assert.deepEqual(a, { press: ['sas_on'] }); // nothing held yet: only the assist
  il.decide({ hold: { gs_kt: 20, trk_rel_deg: 10, agl_m: 15 }, head: { yaw_deg: 10 } }, st);
  assert.equal(il.hold.vel.trk, 50); // 40 + 10
  a = il.step({ ...st, t: 75.05 });
  assert.ok(a.set.cyclic && a.set.collective !== undefined && a.set.pedal !== undefined);
  assert.ok(a.set.cyclic[1] < 0, 'faster than 10 kt asked: nose down (cyclic forward)');
  assert.ok(a.set.collective > 0.46, 'below the height asked: more collective');
  assert.deepEqual(a.head, { yaw_deg: 10 });
  assert.equal(il.step({ ...st, t: 75.1 }).head, undefined); // the head is sent once (the server holds it)
  il.decide({ set: { collective: 0.3 } }, st);
  assert.equal(il.step({ ...st, t: 75.15 }).set.collective, 0.3);
  assert.equal(il.hold.vert, null);
  // on the skids with no climb asked: the collective to the bottom; a climb asked: up, easing on torque
  const skids = { ...st, hud: { ...st.hud, state: 'on-skids', agl_m: 0, tq_psi: 30 }, ground: { drift_fwd_kt: 0, drift_right_kt: 0 } };
  const b = new InnerLoop();
  b.coll = 0.3;
  b.decide({ hold: { vs_fpm: 0 } }, skids);
  b.step({ ...skids, t: 0 });
  assert.ok(b.step({ ...skids, t: 1 }).set.collective < 0.3);
  b.decide({ hold: { vs_fpm: 300 } }, skids);
  const c0 = b.coll;
  assert.ok(b.step({ ...skids, t: 2 }).set.collective > c0);
  const hot = { ...skids, hud: { ...skids.hud, tq_psi: 47 } };
  const c1 = b.coll;
  assert.ok(b.step({ ...hot, t: 3 }).set.collective < c1, 'eases off above 44 psi on the lift-off');
});

test('the ledger prices, caps and refuses', () => {
  const p = PRICES['claude-haiku-5-5'];
  assert.deepEqual(p, { input: 0.10, output: 0.50, cache_read: 0.01, cache_write_5m: 0.125 });
  assert.deepEqual(CAPS, { match_usd: 1, campaign_usd: 20 });
  // ARENA.md's estimate: a 2,000-token cached prefix, a 300-token frame, 30 tokens out: about $0.00007
  const c = costOf('claude-haiku-5-5', { input_tokens: 300, cache_read_input_tokens: 2000, output_tokens: 30, cache_creation_input_tokens: 0 });
  assert.ok(Math.abs(c - 0.000065) < 1e-9, String(c));
  assert.ok(Math.abs(worstCase('claude-haiku-5-5', 4000, 256) - (4000 * 0.125 + 256 * 0.5) / 1e6) < 1e-12);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'arena-bot-ledger-'));
  process.env.NGC_ARENA_LEDGER_DIR = dir;
  try {
    const l = new Ledger('t1', { match_usd: 0.001, campaign_usd: 0.002 });
    assert.ok(l.mayStart().ok);
    const u = { input_tokens: 1000, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 1000 }; // $0.0006
    l.write({ model: 'claude-haiku-5-5', usage: u });
    assert.ok(l.mayCall(0.0003).ok);
    assert.ok(!l.mayCall(0.0005).ok, 'the match cap stops it');
    l.write({ model: 'claude-haiku-5-5', usage: u });
    l.match = 0;
    l.write({ model: 'claude-haiku-5-5', usage: u });
    l.write({ model: 'claude-haiku-5-5', usage: u });
    const t = l.totals();
    assert.equal(t.calls, 4);
    assert.ok(Math.abs(t.usd - 0.0024) < 1e-12);
    assert.ok(!new Ledger('t1', { match_usd: 1, campaign_usd: 0.002 }).mayStart().ok, 'the campaign cap refuses a start');
    assert.throws(() => new Ledger('../x'));
  } finally {
    delete process.env.NGC_ARENA_LEDGER_DIR;
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('the key is read from its file only', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'arena-bot-key-'));
  try {
    assert.equal(readKey(path.join(dir, 'none')), null);
    fs.writeFileSync(path.join(dir, 'env'), '# comment\nANTHROPIC_API_KEY=sk-test-123\n');
    assert.equal(readKey(path.join(dir, 'env')), 'sk-test-123');
    fs.writeFileSync(path.join(dir, 'env2'), 'export ANTHROPIC_API_KEY="sk-q"\n');
    assert.equal(readKey(path.join(dir, 'env2')), 'sk-q');
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('the prompt: byte-identical, cacheable with margin, names nothing of the project', () => {
  for (const inner of [true, false]) {
    const a = fixedPrefix({ inner }), b = fixedPrefix({ inner });
    assert.equal(a, b);
    assert.ok(tokensLowerBound(a) > 3 * 512, `${tokensLowerBound(a)} tokens: well over the 512 the model needs to cache`);
    const sys = systemBlocks(a, briefBlock(BRIEF));
    assert.equal(sys.length, 2);
    assert.ok(sys.every((s) => s.cache_control?.type === 'ephemeral'));
    assert.doesNotMatch(a + BRIEF, /NGC|1980|thrust|jay/i);
  }
  const u = userMessage(FULL, [{ t: 1.5, text: '{hold: {vs_fpm: 300}}' }]);
  assert.match(u, /^YOUR LAST DECISIONS/);
  assert.ok(u.endsWith(FULL));
});

test('the mock answers in the forms the harness reads', () => {
  for (const inner of [true, false]) {
    const m = new MockPilot({ inner, delayMs: 300 });
    const d = readDecision(m.decide(FINDINGS_FULL), inner);
    assert.ok(inner ? d.hold : d.set);
    assert.ok(d.head);
  }
});

test('decision delays from the session\'s record', () => {
  const rec = 'ngc-arena record v0 seed 0\n100\t{seq: 94}\n106\t{seq: 100, set: {collective: 0.5}}\n215\t{seq: 210}\n216\t{seq: 210, set: {pedal: 0.1}}\n';
  const calls = [{ applied: true, frameSeq: 100, carrierSeq: 210 }, { applied: true, frameSeq: 94, carrierSeq: 100 }, { applied: false }];
  assert.deepEqual(recordDelays(rec, calls), [(216 - 100) / 360 * 1000, (106 - 94) / 360 * 1000]);
});

test('the curve cell beside a flight', async () => {
  const { curveCell } = await import('../src/table.mjs');
  assert.deepEqual(curveCell(2.97, 300), { rate: 2, delay: 200, delivered: 3, score: 189 });
  assert.deepEqual(curveCell(4.2, 380), { rate: 4, delay: 400, delivered: 5, score: 628 });
  assert.deepEqual(curveCell(0.6, 1600), { rate: 1, delay: 1500, delivered: 0, score: -1551 });
});
