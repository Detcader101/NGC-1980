#!/usr/bin/env node
// fitall.mjs - measure the M60A3 model against MS52223(AT) sheet 1: renders the side and front silhouette masks from
// dev/m60-ref.html (?ref=side|front&mask=1) at the crops' pixel sizes (side 1370 x 744, front 850 x 688) and runs
// fit.mjs on trace-side.json / trace-front.json (runs through the traced body, like the tracer: detached parts such as
// the searchlight ahead of the hull, the gun tube and the antennas are measured by neither).
//   CHROME_PATH=... node blueprint/m60a3/fitall.mjs [--url http://127.0.0.1:8843/] [--out dir] [--nomask] [--q "&model=base"]
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const D = path.dirname(fileURLToPath(import.meta.url)), TOOLS = path.resolve(D, '../..');
const arg = k => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : null; };
const base = arg('--url') || 'http://127.0.0.1:8843/', out = arg('--out') || path.join(TOOLS, 'runs', 'm60fit'); fs.mkdirSync(out, { recursive: true });
const q = arg('--q') || '';
const sizes = { side: [1370, 744], front: [850, 688] };
if (!process.argv.includes('--nomask')) for (const v of ['side', 'front']) execFileSync('node', [path.join(TOOLS, 'blueprint/pageshot.mjs'), base + 'dev/m60-ref.html?ref=' + v + '&mask=1' + q, path.join(out, 'mask-' + v + '.png'), ...sizes[v].map(String), '--wait', '1500'], { stdio: 'inherit' });
for (const v of ['side', 'front'])
  execFileSync('node', [path.join(TOOLS, 'blueprint/fit.mjs'), path.join(D, 'trace-' + v + '.json'), '--' + v, path.join(out, 'mask-' + v + '.png'), '--length', '6.947', '--runs', v, '--json', path.join(out, 'fit-' + v + '.json')], { stdio: 'inherit' });
