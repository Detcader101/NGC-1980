// Golden: where the damage views put their smoke and fire (units/air/c130dmgview.js, sr71dmgview.js,
// rotary/ch46dmgview.js): for a damage state, the calls each view makes on its sim/damagefx.js emitter set (id, the
// part's point in the model frame, kind, strength). The emitter set's own rule (rates, dice, the particles) is
// sim/damagefx.js, ported in ngc-war. Each view is built for real; its emitter set's `emit` is replaced by a recorder.
import { useThree, game, sampler, writeGolden, report } from '../lib.mjs';
import { installCanvasStub } from '../models/_support/canvas-stub.mjs';

installCanvasStub();
useThree();
const THREE = await import('three');
const { buildC130DamageView } = await game('units/air/c130dmgview.js');
const { buildSR71DamageView } = await game('units/air/sr71dmgview.js');
const { buildCH46DamageView } = await game('units/air/rotary/ch46dmgview.js');
const fx = { ear: null };   // an fx that is there (the views skip everything without one); emit never reaches it
const r = sampler(4242);
const pick = (p, a, b) => (r() < p ? a : b);
const rec = calls => (id, at, kind, k, dt) => calls.push({ id, at: [at[0], at[1], at[2]], kind, k, dt });

const cases = [];
{   // CH-46: engines (fire / smoke / oil by the engine's light), transmissions, fuel, hydraulics
  const V = buildCH46DamageView(null, { group: new THREE.Group() }, fx), steps = [];
  for (let i = 0; i < 60; i++) {
    const P = {
      dmg: { fire: [pick(0.2, 1, 0), pick(0.2, 1, 0)] },
      hp: { eng1: pick(0.5, r(), 1), eng2: pick(0.5, r(), 1), fxmsn: pick(0.4, r() * 0.6, 1), axmsn: pick(0.4, r() * 0.6, 1), fuel: pick(0.4, r(), 1), hyd: pick(0.3, r() * 0.5, 1), hyd2: pick(0.3, undefined, pick(0.5, r() * 0.5, 1)) },
      S: { eng: [{ lit: r() < 0.5 }, { lit: r() < 0.5 }], rpm: pick(0.8, 1, 0.2) }, fuel: pick(0.8, 500, 0), sys: { volts: 24 },
    };
    const dt = i % 13 === 5 ? 0 : 1 / 60, calls = [];
    V.fxv.emit = rec(calls); V.update(P, dt, [0, 0, -40]);
    steps.push({ input: { ...P, dt, hp: { ...P.hp, hyd2: P.hp.hyd2 ?? null } }, calls });
  }
  cases.push({ name: 'ch46', input: {}, steps });
}
{   // C-130: four engines (fire, smoke / oil, an oil leak), the wing tanks' leaks, two hydraulic systems
  const V = buildC130DamageView(null, fx), root = new THREE.Group(), steps = [];
  const healthy = { hp: { eng1: 1, eng2: 1, eng3: 1, eng4: 1, hydUtil: 1, hydBoost: 1 }, fire: [0, 0, 0, 0], oilLeak: [0, 0, 0, 0], oilQ: [1, 1, 1, 1], leakL: 0, leakR: 0, hydQ: { util: 1, boost: 1 }, lit: new Set(), bottles: 2, leak: 0 };
  V.update(healthy, { eng: [0, 1, 2, 3].map(() => ({ run: true, N: 1 })), fuel: 1, vel: [0, 0, 0] }, 1 / 60, false, root);   // makes its emitter set
  for (let i = 0; i < 60; i++) {
    const q = () => pick(0.5, r(), 1);
    const D = {
      ...healthy, hp: { eng1: q(), eng2: q(), eng3: q(), eng4: q(), hydUtil: q(), hydBoost: q() },
      fire: [0, 1, 2, 3].map(() => pick(0.15, 1, 0)), oilLeak: [0, 1, 2, 3].map(() => pick(0.4, r(), 0)), oilQ: [0, 1, 2, 3].map(() => pick(0.8, r(), 0)),
      leakL: pick(0.3, r() * 3, 0), leakR: pick(0.3, r() * 3, 0), hydQ: { util: pick(0.8, r(), 0.01), boost: pick(0.8, r(), 0.01) },
    };
    const S = { eng: [0, 1, 2, 3].map(() => ({ run: r() < 0.6, N: pick(0.7, r(), 0.1) })), fuel: pick(0.8, 1000, 0), vel: [0, 0, -100] };
    const dt = i % 11 === 4 ? 0 : 1 / 60, calls = [];
    V.fxv.emit = rec(calls); V.update(D, S, dt, false, root);
    const { lit, ...plainD } = D;
    steps.push({ input: { D: plainD, S, dt }, calls });
  }
  cases.push({ name: 'c130', input: {}, steps });
}
{   // SR-71: two J58s (fire, smoke / oil by running), hydraulics by system, the fuel leak at three points
  const V = buildSR71DamageView({ panel: new THREE.Group() }, { group: new THREE.Group() }, fx), steps = [];
  for (let i = 0; i < 60; i++) {
    const q = () => pick(0.5, r(), 1);
    const D = {
      fire: [pick(0.2, 1, 0), pick(0.2, 1, 0)], derich: [false, false], caution: false, warning: false, lit: new Set(),
      hp: { engL: q(), engR: q(), hydA: q(), hydB: q(), hydL: q(), hydR: q() },
      hydQ: { A: pick(0.7, r() * 0.2, 0), B: pick(0.7, r() * 0.2, 0), L: pick(0.7, r() * 0.2, 0), R: pick(0.7, r() * 0.2, 0) }, leak: pick(0.4, r() * 8, 0),
    };
    const A = { eng: [{ run: r() < 0.6 }, { run: r() < 0.6 }], fuel: pick(0.8, 30000, 0), vel: [0, 0, -900] };
    const dt = i % 9 === 3 ? 0 : 1 / 60, calls = [];
    V.fxv.emit = rec(calls); V.update(D, A, dt, false);
    const { lit, ...plainD } = D;
    steps.push({ input: { D: plainD, A, dt }, calls });
  }
  cases.push({ name: 'sr71', input: {}, steps });
}
report(writeGolden('fx/dmgviews.json', { module: 'units/air/c130dmgview.js, sr71dmgview.js, rotary/ch46dmgview.js', cases }));
