// Shared by the ship canvas exporters (tools/golden/models/canvas-naval-*.mjs): build a ship on recording canvases
// (tools/golden/canvas/_support/tape.mjs, instead of the canvas stub naval-*.mjs use) and write the canvases its
// materials name as tapes. Rust side: native/crates/ngc-models-naval/tests/canvas_ships.rs.
import { writeGolden } from '../../lib.mjs';
import { installCanvasTape, tapeOf } from '../../canvas/_support/tape.mjs';
import { setup } from './navalgeo.mjs';

let made = null;
/** Before any game import: recording canvases, then the naval exporters' set-up (the stub then stays out). */
export function setupTape() { made = installCanvasTape(); setup(); }

/** Every canvas a material under `root` maps, in traverse order, without repeats. */
export function mappedCanvases(root) {
  const out = [];
  root.traverse(o => { if (!o.isMesh) return; for (const m of [].concat(o.material)) { const im = m && m.map && m.map.image; if (im && !out.includes(im)) out.push(im); } });
  return out;
}

/** One model's cases: `<prefix>names` (the names in creation order), then `<prefix><name>` per canvas (its tape).
 * `canvases`: { name: canvas }. */
export function canvasCases(canvases, prefix = '') {
  const order = Object.entries(canvases).sort((a, b) => made.indexOf(a[1]) - made.indexOf(b[1])).map(([k]) => k);
  if (order.some(k => made.indexOf(canvases[k]) < 0)) throw new Error(`${prefix}: a canvas that was not made by document.createElement`);
  const cases = [{ name: `${prefix}names`, input: {}, output: { order } }];
  for (const [name, cv] of Object.entries(canvases)) cases.push({ name: `${prefix}${name}`, input: {}, output: tapeOf(cv) });
  return cases;
}

/** The golden of one model's canvases (case names without a prefix). */
export function writeCanvases(file, module, canvases) {
  return writeGolden(file, { module, cases: canvasCases(canvases) });
}
