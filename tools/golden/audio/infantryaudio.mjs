#!/usr/bin/env node
// Golden for game/js/units/infantry/infantryaudio.js (InfantryAudio: the man on foot: his weapons' reports near and
// far with their echoes and the passing round's crack, impacts by material, explosions, the weapons' mechanics,
// footsteps by surface, gait, load and stance with the gear's rattle, first aid, swimming, a ladder's rungs, the
// breath and the heartbeat) on a fresh Sfx and the recording AudioContext, made as marine.js `A()` makes it
// (new InfantryAudio(sfx.ctx, sfx.master); init()). One case per family (each on a fresh Sfx, the random stream seeded
// afresh), so that each family's values and bit-identical share can be stated on its own:
//   uninit     every function before init() (no-ops), then init() twice (the second a no-op)
//   shots      every weapon own (dist 0 and 1.5) with and without the echo, far (150 m, 600 m) with and without, the
//              crack options (miss and delay, miss undefined, delay undefined), the defaults (weapon / dist / pan
//              undefined), pans beyond +-1
//   cracks     crack() defaults, near (the whine), at the 1.5 m edge, far, delayed
//   impacts    every material (steel, armour, water, wood, brick, concrete, the default branch: soil, flesh, undefined)
//              stopped and ricocheting, near and far, the defaults
//   explosions near, far with a pan, a dud (size 0.2), the defaults
//   mech       every name of the switch on the M16A1, the ones that differ on the M60 / M1911A1 / M203, the default
//              branch (an unknown name, safeTrigger), the weapon undefined
//   footsteps  every surface at a walk; every gait x stance x load (10, 24, 30, 40) on dirt and on metal; the
//              defaults (footstep() and a surface only); the nested gear() each time
//   gear       gear() called on its own: defaults, every gait and stance, light and heavy
//   aid        every kind and the default branch, aid() with no kind
//   misc       swim (default and weak), rung, gasp
//   body       per frame (16 ms): at rest, after a sprint (heartbeats, the 1.4 breath), the breath held, depth under
//              0.35, hr just over 150, a pause in the calls (the heart's 60 / hr gate)
// The Rust test (native/crates/ngc-audio/tests/infantry.rs) replays the steps on ngc_audio::infantryaudio.
//   node tools/golden/audio/infantryaudio.mjs
import { writeGolden, report, game } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const { InfantryAudio } = await game('units/infantry/infantryaudio.js');
const SEED = 19800411, STEP = 768;
const make = sfx => {
  let A = null;
  const m = { make: () => { A = new InfantryAudio(sfx.ctx, sfx.master); } };
  for (const f of ['init', 'shot', 'crack', 'impact', 'explosion', 'mech', 'footstep', 'gear', 'aid', 'swim', 'rung', 'body', 'gasp']) m[f] = (...a) => A[f](...a);
  return m;
};
// a case: sfx.init, make, init, then the calls, one every `gap` steps of 16 ms
const run = (name, calls, { gap = 8, init = true } = {}) => {
  const steps = [{ frame: 0, fn: 'sfx.init' }, { frame: 0, fn: 'make' }];
  if (init) steps.push({ frame: STEP, fn: 'init' });
  let k = 2;
  for (const c of calls) {
    if (c.skip) { k += c.skip; continue; }
    steps.push({ frame: k * STEP, fn: c[0], args: c.slice(1) });
    if (!c.same) k += gap;
  }
  return { name, input: { seed: SEED, steps }, output: runScript(make, steps, SEED) };
};
const W = ['M16A1', 'M60', 'M1911A1', 'M203', 'M72A2', 'M2'];
const cases = [];

// ---- before init: every function returns; then init twice
{
  const pre = [['shot', { weapon: 'M16A1' }], ['crack', 1], ['impact', 'steel', 20], ['explosion', 30], ['mech', 'magIn'], ['footstep', 'grass', 'run', 30, 'stand'],
    ['gear', 'run', 30, 'stand'], ['aid', 'dress'], ['swim', 1], ['rung'], ['body', { phase: 1, depth: 0.9, rate: 40, held: false, hr: 180 }], ['gasp']];
  cases.push(run('uninit', [...pre, ['init'], ['init'], ['body', { phase: 1, depth: 0.9, rate: 40, held: false, hr: 180 }]], { init: false, gap: 2 }));
}
// ---- shots
{
  const c = [];
  for (const w of W) {
    c.push(['shot', { weapon: w, dist: 0 }], ['shot', { weapon: w, dist: 0, echo: false }], ['shot', { weapon: w, dist: 1.5, pan: 0.3 }]);
    c.push(['shot', { weapon: w, dist: 150, pan: 0.4 }], ['shot', { weapon: w, dist: 600, pan: -0.7, echo: false }]);
    c.push(['shot', { weapon: w, dist: 300, pan: -0.2, crack: { miss: 1, delay: 0.05 } }]);
  }
  c.push(['shot', {}], ['shot', { dist: 80 }], ['shot', { weapon: 'M60', dist: 40, pan: 2.5 }], ['shot', { weapon: 'M60', dist: 40, pan: -3 }]);
  c.push(['shot', { weapon: 'M16A1', dist: 200, crack: { miss: 4 } }], ['shot', { weapon: 'M16A1', dist: 200, crack: {} }], ['shot', { weapon: 'M16A1', dist: 0, crack: { delay: 0.2 } }]);
  c.push(['shot', { weapon: 'M16A1', dist: 2000, pan: 0.9 }], ['shot', { weapon: 'M16A1', dist: 2, echo: true }]);
  // a burst on automatic: three rounds a frame apart
  for (let i = 0; i < 3; i++) c.push(['shot', { weapon: 'M16A1', dist: 0 }], { skip: 4 });
  cases.push(run('shots', c));
}
// ---- cracks
cases.push(run('cracks', [['crack'], ['crack', 0.2], ['crack', 1.4, 0.1], ['crack', 1.5], ['crack', 10], ['crack', 0.5, 0.3], ['crack', 3]]));
// ---- impacts
{
  const c = [];
  for (const m of ['steel', 'armour', 'water', 'wood', 'brick', 'concrete', 'soil', 'flesh']) for (const r of ['stop', 'ricochet']) c.push(['impact', m, 35, 0.3, r]);
  c.push(['impact', 'steel', 400, -0.6, 'stop'], ['impact', 'soil', 0, 0, 'ricochet'], ['impact', 'dirt'], ['impact'], ['impact', 'wood', 1200, 1]);
  cases.push(run('impacts', c));
}
// ---- explosions
cases.push(run('explosions', [['explosion', 5, 0, 1], ['explosion', 800, 0.5, 1], ['explosion', 40, -0.3, 0.2], ['explosion'], ['explosion', 150], ['explosion', 0, 0, 2]], { gap: 40 }));
// ---- mechanics
{
  const names = ['magOut', 'magIn', 'slap', 'chargeBack', 'chargeFwd', 'boltRelease', 'close', 'fa', 'selector', 'click', 'coverOpen', 'coverClose', 'beltOn',
    'barrelLatch', 'barrelOut', 'barrelIn', 'open', 'insert', 'extend', 'arm', 'pin', 'brass', 'drop', 'stance', 'bipod', 'deadTrigger', 'safeTrigger', 'eject'];
  const c = names.map(n => ['mech', n, 'M16A1']);
  for (const n of ['chargeBack', 'chargeFwd', 'boltRelease', 'close', 'coverOpen', 'beltOn', 'barrelOut']) c.push(['mech', n, 'M60']);
  for (const n of ['chargeFwd', 'chargeBack', 'slap']) c.push(['mech', n, 'M1911A1']);
  c.push(['mech', 'close', 'M203'], ['mech', 'open', 'M203'], ['mech', 'extend', 'M72A2'], ['mech', 'arm', 'M72A2'], ['mech', 'magIn'], ['mech', 'chargeFwd'], ['mech', 'brass', 'M60']);
  cases.push(run('mech', c));
}
// ---- footsteps
{
  const c = [];
  for (const s of ['grass', 'dirt', 'sand', 'mud', 'rock', 'concrete', 'wood', 'metal', 'water', 'soil']) c.push(['footstep', s, 'walk', 20, 'stand']);
  for (const s of ['dirt', 'metal']) for (const g of ['walk', 'run', 'sprint', 'crawl']) for (const st of ['stand', 'crouch', 'prone']) for (const l of [10, 24, 30, 40]) c.push(['footstep', s, g, l, st]);
  for (const s of ['grass', 'sand', 'water', 'wood']) c.push(['footstep', s, 'run', 30, 'stand'], ['footstep', s, 'sprint', 24, 'crouch']);
  c.push(['footstep'], ['footstep', 'rock'], ['footstep', 'mud', 'run']);
  cases.push(run('footsteps', c, { gap: 3 }));
}
// ---- gear on its own
{
  const c = [['gear']];
  for (const g of ['walk', 'run', 'sprint', 'crawl']) for (const st of ['stand', 'crouch', 'prone']) for (const l of [10, 23, 40]) c.push(['gear', g, l, st]);
  for (let i = 0; i < 12; i++) c.push(['gear', i % 2 ? 'run' : 'walk', 30, 'stand']);
  cases.push(run('gear', c, { gap: 3 }));
}
// ---- first aid
cases.push(run('aid', ['dress', 'pack', 'seal', 'tq', 'tightenTQ', 'sling', 'opioid', 'splint', 'smelling', 'ammonia', 'chestSeal', undefined].map(k => (k === undefined ? ['aid'] : ['aid', k])), { gap: 100 }));
// ---- swim, rung, gasp
cases.push(run('misc', [['swim'], ['swim', 0.35], ['swim', 1], ['rung'], ['rung'], ['rung'], ['gasp'], ['gasp']], { gap: 20 }));
// ---- the body, per frame
{
  const c = [];
  let ph = 0;
  const seg = (n, f) => { for (let i = 0; i < n; i++) { const b = f(i); ph += (2 * Math.PI * b.rate / 60) * 0.016; c.push(['body', { phase: ph, ...b }]); } };
  seg(120, () => ({ depth: 0.4, rate: 14, held: false, hr: 72 }));                                     // at rest
  seg(250, i => ({ depth: 0.95 - i * 0.001, rate: 38, held: false, hr: 182 - i * 0.05 }));             // after a sprint
  seg(60, () => ({ depth: 0.8, rate: 30, held: true, hr: 165 }));                                      // the breath held
  c.push(['gasp']);
  seg(60, i => ({ depth: 0.3, rate: 22, held: false, hr: 151 + i * 0.1 }));                            // shallow, the heart just over 150
  c.push({ skip: 60 });                                                                                 // no calls for a second
  seg(40, () => ({ depth: 0.6, rate: 31, held: 0, hr: 158 }));                                         // held given as a number
  seg(40, () => ({ depth: 0.7, rate: 25, held: 1, hr: 150 }));
  cases.push(run('body', c, { gap: 1 }));
}

report(writeGolden('audio/infantryaudio.json', { module: 'audio/infantryaudio', seed: SEED, cases }));
