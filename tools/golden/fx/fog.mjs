// Golden: game/js/fog.js, the fog of war's grid (createFog: update from sight circles and photo-intel circles that
// expire, the explored memory, the texture bytes, visibleAt / exploredAt, explore, reset, enabled off).
// Case "small" (N 24): the whole state after every call (vis, exp as f32 hex, the texture bytes, the intel list), so the
// test replays one call from each recorded state. Case "game" (the game's N 112): sha256 of the three arrays after each
// call and the queries, replayed in order. performance.now() is the script's clock.
import { useThree, game, sampler, writeGolden, report, sha256, leBytes } from '../lib.mjs';

useThree();
const { createFog } = await game('fog.js');
let now = 0;
Object.defineProperty(performance, 'now', { value: () => now * 1000, configurable: true, writable: true });
const hex = a => Buffer.from(a.buffer, a.byteOffset, a.byteLength).toString('hex');

function script(fog, bound, r, nSteps) {
  const ops = [];
  const src = () => ({ x: r.range(-bound * 1.1, bound * 1.1), z: r.range(-bound * 1.1, bound * 1.1), r: r.range(bound * 0.02, bound * 0.4) });
  for (let i = 0; i < nSteps; i++) {
    const t = i * 0.7, k = i % 7;
    if (k === 0) ops.push({ f: 'update', now: t, sources: [src(), src()] });
    else if (k === 1) ops.push({ f: 'intel', s: { ...src(), until: t + 1.5 } });
    else if (k === 2) ops.push({ f: 'update', now: t, sources: [src()] });
    else if (k === 3) ops.push({ f: 'explore', now: t, x: r.range(-bound, bound), z: r.range(-bound, bound), r: r.range(bound * 0.05, bound * 0.3) });
    else if (k === 4) ops.push({ f: 'enabled', on: i % 14 !== 4 });
    else if (k === 5) ops.push({ f: 'update', now: t, sources: [] });
    else ops.push(i === 27 ? { f: 'reset' } : { f: 'update', now: t, sources: [src(), src(), src()] });
  }
  return ops;
}
function apply(fog, op) {
  if (op.now !== undefined) now = op.now;
  if (op.f === 'update') fog.update(op.sources);
  else if (op.f === 'intel') fog.intel.push({ ...op.s });
  else if (op.f === 'explore') fog.explore(op.x, op.z, op.r);
  else if (op.f === 'enabled') fog.enabled = op.on;
  else if (op.f === 'reset') fog.reset();
}
const queries = (fog, bound, r) => {
  const pts = []; for (let i = 0; i < 40; i++) pts.push([r.range(-bound * 1.05, bound * 1.05), r.range(-bound * 1.05, bound * 1.05)]);
  return { pts, visible: pts.map(([x, z]) => fog.visibleAt(x, z)), explored: pts.map(([x, z]) => fog.exploredAt(x, z)) };
};

const cases = [];
{
  const bound = 1000, N = 24, fog = createFog(bound, N), r = sampler(77), ops = script(fog, bound, r, 34);
  const state = () => ({ enabled: fog.enabled, intel: fog.intel.map(s => ({ ...s })), vis: hex(fog.vis), exp: hex(fog.exp), data: hex(fog.tex.image.data) });
  const steps = [{ op: { f: 'init' }, state: state() }];
  for (const op of ops) { apply(fog, op); steps.push({ op, state: state(), q: queries(fog, bound, r) }); }
  cases.push({ name: 'small', input: { bound, N }, steps });
}
{
  const bound = 6000, fog = createFog(bound), r = sampler(78), ops = script(fog, bound, r, 12);
  const steps = [];
  for (const op of ops) {
    apply(fog, op);
    steps.push({ op, vis: sha256(leBytes(fog.vis)), exp: sha256(leBytes(fog.exp)), data: sha256(leBytes(fog.tex.image.data)), intel: fog.intel.length, q: queries(fog, bound, r) });
  }
  cases.push({ name: 'game', input: { bound, N: fog.N }, steps });
}
report(writeGolden('fx/fog.json', { module: 'fog.js', cases }));
