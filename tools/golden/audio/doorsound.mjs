#!/usr/bin/env node
// Golden for the sound in game/js/interiors/interiors.js (doorSound(e): latches, hinges, watertight dogs, garage and
// barn doors) on a fresh Sfx and the recording AudioContext. doorSound is a closure of createInteriors (which needs
// the scene), so its source is taken from interiors.js as it stands and run on its own with the two names it reads
// from the closure (sfx, IN.cam): the function itself is the oracle's, unchanged. Every door kind, open / shut /
// locked, near and far (and out of earshot), with and without a camera.
// The Rust test (native/crates/ngc-audio/tests/modules.rs) replays the steps on ngc_audio::doorsound.
//   node tools/golden/audio/doorsound.mjs
import fs from 'node:fs';
import path from 'node:path';
import { writeGolden, report, ROOT } from '../lib.mjs';
import { runScript } from './_support/script.mjs';

const src = fs.readFileSync(path.join(ROOT, 'game', 'js', 'interiors', 'interiors.js'), 'utf8');
const at = src.indexOf('  function doorSound(e) {');
if (at < 0) throw new Error('doorSound not found in interiors.js');
let i = src.indexOf('{', at), depth = 0;
for (; i < src.length; i++) { if (src[i] === '{') depth++; else if (src[i] === '}' && --depth === 0) break; }
const fnSrc = src.slice(at, i + 1);
const bind = new Function('sfx', 'IN', `${fnSrc}\nreturn doorSound;`);

const SEED = 19800411, STEP = 768;
const make = sfx => { const IN = { cam: null }; const doorSound = bind(sfx, IN); return { door: (e, cam) => { IN.cam = cam ? { position: { x: cam.x, y: 0, z: cam.z } } : null; doorSound({ D: { cx: e.cx, cz: e.cz, d: { kind: e.kind } }, open: e.open, shut: e.shut, locked: e.locked }); } }; };
const steps = [{ frame: 0, fn: 'door', args: [{ kind: 'house', cx: 0, cz: 0, open: true }, null] }, { frame: 0, fn: 'sfx.init' }];
const kinds = ['house', 'inner', 'shop', 'church', 'mil', 'barn', 'garage', 'wt', 'hatch', 'gate'];
let k = 0;
for (const kind of kinds) {
  for (const ev of [{ open: true }, { open: false }, { open: false, shut: true }, { open: false, locked: true }]) {
    k++;
    const cam = k % 5 === 0 ? null : { x: 3 + (k % 7) * 4, z: -2 + (k % 3) };
    steps.push({ frame: k * 4 * STEP, fn: 'door', args: [{ kind, cx: 1.5, cz: 0.5, ...ev }, cam] });
  }
}
steps.push({ frame: (k + 1) * 4 * STEP, fn: 'door', args: [{ kind: 'wt', cx: 0, cz: 0, open: true }, { x: 150, z: 0 }] });   // out of earshot
const cases = [{ name: 'doors', input: { seed: SEED, steps }, output: runScript(make, steps, SEED) }];
report(writeGolden('audio/doorsound.json', { module: 'audio/doorsound', seed: SEED, cases }));
