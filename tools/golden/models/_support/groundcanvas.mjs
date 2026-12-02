// Shared by the ground vehicles' canvas exporters (tools/golden/models/canvas-ground-*.mjs): recording canvases in
// place of the canvas stub, Math.random seeded around each build and stamped at every canvas made (how many numbers
// the generator had given when the canvas was made: the drawing's dice start there), and a recorder that turns the
// canvases a build made into cases under the names the Rust port gives them (in creation order).
// Rust side: native/crates/ngc-models-ground/tests/canvas_ground.rs.
//
//   const C = setupCanvases();                 // before importing the game modules
//   C.record(cases, 'm151', [names...], () => build(), input)
//     -> cases `<model> canvases` { keys, sizes, randomAt, randomCalls, ...extra } and `<model> <name>` (each tape)
import { seedRandom } from '../../lib.mjs';
import { installCanvasTape, tapeOf } from '../../canvas/_support/tape.mjs';

export const SEED = 1980;

export function setupCanvases() {
  const made = installCanvasTape();
  let rand = null;
  const stamps = [];
  { const mk = document.createElement; document.createElement = (...a) => { stamps.push(rand ? rand.calls : 0); return mk(...a); }; }
  // build() runs with Math.random = mulberry32(seed); returns what build() returned (its `extra` merged into the head)
  // keys: the names in creation order, or a count (the names are then `#0`, `#1`...: the test pairs them with the
  // port's names by position)
  function record(cases, model, keys, build, input = {}, seed = SEED) {
    const first = made.length;
    rand = seedRandom(seed);
    let out;
    try { out = build(); } finally { rand.restore(); }
    const cvs = made.slice(first), at = stamps.slice(first);
    if (typeof keys === 'number') keys = Array.from({ length: cvs.length }, (_, i) => '#' + i);
    if (cvs.length !== keys.length) throw new Error(`${model}: ${cvs.length} canvases made, ${keys.length} named`);
    cases.push({ name: `${model} canvases`, input: { seed, ...input }, output: { keys, sizes: cvs.map(c => [c.width, c.height]), randomAt: at, randomCalls: rand.calls, ...(out && out.extra) } });
    cvs.forEach((c, i) => cases.push({ name: `${model} ${keys[i]}`, input: {}, output: tapeOf(c) }));
    rand = null;
    return { out, canvases: cvs };
  }
  return { made, record };
}

/** modelkit.js decalTex keys: `starTex(ring)` and `stencilTex(text, w, h, color)` as the cache names them. */
export const starKey = ring => 'star' + ring;
export const stKey = (text, w = 512, h = 96, color = '#e2dfcf') => 'st:' + text + w + h + color;
