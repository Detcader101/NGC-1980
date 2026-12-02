#!/usr/bin/env node
// fitall.mjs - measure the M113A2 model against TM 55-2350-224-14 fig. 1-4: renders the side and front silhouette masks from
// dev/m60-ref.html (?model=m113&ref=m113side|m113rear&mask=1) at the crops' pixel sizes (side 540 x 250, rear 320 x 215) and runs
// fit.mjs on trace-side.json / trace-front.json (runs through the traced body, like the tracer: detached parts such as
// the searchlight ahead of the hull, the gun tube and the antennas are measured by neither).
//   CHROME_PATH=... node blueprint/m60a3/fitall.mjs [--url http://127.0.0.1:8843/] [--out dir] [--nomask] [--q "&model=base"]
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const D = path.dirname(fileURLToPath(import.meta.url)), TOOLS = path.resolve(D, '../..');
const arg = k => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : null; };
const base = arg('--url') || 'http://127.0.0.1:8843/', out = arg('--out') || path.join(TOOLS, 'runs', 'm113fit'); fs.mkdirSync(out, { recursive: true });
const q = arg('--q') || '&model=m113';   // --q '&model=m113base': the pre-blueprint model
const sizes = { side: [540, 250], front: [320, 215] }, REFS = { side: 'm113side', front: 'm113rear' };
if (!process.argv.includes('--nomask')) for (const v of ['side', 'front']) execFileSync('node', [path.join(TOOLS, 'blueprint/pageshot.mjs'), base + 'dev/m60-ref.html?ref=' + REFS[v] + '&mask=1' + q, path.join(out, 'mask-' + v + '.png'), ...sizes[v].map(String), '--wait', '1500'], { stdio: 'inherit' });
for (const v of ['side', 'front'])
  execFileSync('node', [path.join(TOOLS, 'blueprint/fit.mjs'), path.join(D, 'trace-' + (v === 'front' ? 'rear' : 'side') + '.json'), '--' + v, path.join(out, 'mask-' + v + '.png'), '--length', '4.864', '--runs', v, '--json', path.join(out, 'fit-' + v + '.json')], { stdio: 'inherit' });
