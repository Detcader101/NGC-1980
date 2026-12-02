// Read-only instrumentation of a game module for the golden exporters of the air domain.
//
// The flight models keep part of their state in closure variables (hueyfm.js: the skid slip anchors `slip` and the
// touchdown latch `wasDown`; airframe.js: the SAS flyaway timer `flyT`). A one-step comparison has to start the Rust
// model from the complete JS state, so the exporter needs to read those variables. This module registers a Node
// load hook that appends an accessor object (`H.__hidden` / `A.__hidden`) just before the factory's `return`:
// nothing in the arithmetic is touched, and each patch must match exactly once or the export fails.
// The file under game/js is never written: the patch is applied to the source text as Node loads it.
import { register } from 'node:module';

/** patches: { 'hueyfm.js': [[find, replace], ...] } keyed by the path tail of the module URL. Call before importing. */
export function instrument(patches) {
  const table = JSON.stringify(patches);
  register('data:text/javascript,' + encodeURIComponent(`
const P = ${table};
export async function load(url, ctx, next) {
  const r = await next(url, ctx);
  for (const tail of Object.keys(P)) {
    if (!url.endsWith('/game/js/' + tail)) continue;
    let s = typeof r.source === 'string' ? r.source : new TextDecoder().decode(r.source);
    for (const [find, rep] of P[tail]) {
      const n = s.split(find).length - 1;
      if (n !== 1) throw new Error('instrument ' + tail + ': patch found ' + n + ' times: ' + JSON.stringify(find));
      s = s.replace(find, () => rep);
    }
    return { ...r, source: s, shortCircuit: true };
  }
  return r;
}`));
}
