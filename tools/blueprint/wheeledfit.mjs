#!/usr/bin/env node
// wheeledfit.mjs - measure a wheeled unit against its polytrace.mjs trace: renders the body masks from
// dev/wheeled-ref.html?unit=<u>&ref=<view>&mask=1 at the trace's virtual drawing size and runs fit.mjs on them, and
// (with --overlay) saves the overlays: the model translucent over the registered reference with the traced outline.
//   CHROME_PATH=... node blueprint/wheeledfit.mjs <unit> [--url http://127.0.0.1:8841/] [--out dir] [--views side,top,front]
//        [--length m] [--s '{variant json}'] [--overlay] [--json fit.json] [-- extra fit.mjs flags]
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const D = path.dirname(fileURLToPath(import.meta.url)), TOOLS = path.resolve(D, '..');
const argv = process.argv.slice(2), dd = argv.indexOf('--'), extra = dd >= 0 ? argv.splice(dd).slice(1) : [];
const arg = k => { const i = argv.indexOf(k); return i >= 0 ? argv[i + 1] : null; };
const unit = argv[0], base = arg('--url') || 'http://127.0.0.1:8841/', out = arg('--out') || path.join(TOOLS, 'runs', unit + 'fit');
const views = (arg('--views') || 'side,top,front').split(','), s = (arg('--s') ? '&s=' + encodeURIComponent(arg('--s')) : '') + (arg('--model') ? '&model=' + arg('--model') : '') + (arg('--q') || '');   // --q '&glass=1&skip=...': extra page parameters
const tracePath = path.join(TOOLS, '../game/js/units/wheeled/' + unit + 'trace.json'), T = JSON.parse(fs.readFileSync(tracePath, 'utf8'));
fs.mkdirSync(out, { recursive: true });
const shot = (q, file, C) => execFileSync('node', [path.join(TOOLS, 'blueprint/pageshot.mjs'), base + 'dev/wheeled-ref.html?unit=' + unit + q + s, file, String(C.W), String(C.H), '--wait', '1500'], { stdio: ['ignore', 'pipe', 'inherit'] });
const flags = [];
for (const v of views) { const C = T.calibration[v]; if (!C) continue; shot('&ref=' + v + '&mask=1', path.join(out, 'mask-' + v + '.png'), C); flags.push('--' + v, path.join(out, 'mask-' + v + '.png'));
  if (argv.includes('--overlay')) { shot('&ref=' + v + '&sil=1', path.join(out, 'ref_' + v + '.png'), C); shot('&ref=' + v + '&photo=1&refa=1', path.join(out, 'photo_' + v + '.png'), C); } }
execFileSync('node', [path.join(TOOLS, 'blueprint/fit.mjs'), tracePath, ...flags, '--length', arg('--length') || '3.378', '--json', arg('--json') || path.join(out, 'fit.json'), ...extra], { stdio: 'inherit' });
