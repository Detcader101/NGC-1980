#!/usr/bin/env node
// fitall.mjs - measure the C-130 model against the USAF T.O. three-view (corrected by correct.mjs): renders the side
// and top silhouette masks from dev/c130-ref.html (?ref=side|top&mask=1) at the drawing's pixel size and runs fit.mjs
// on c130trace.json.
//   CHROME_PATH=... node blueprint/c130h/fitall.mjs [--url http://127.0.0.1:8817/] [--out dir] [--json fit.json] [--nomask]
// Side: every column with both outlines (the wing fairing and the fin above the roof, the wheels below the belly are
// masked in the trace; the props, gear and antennas in the mask). Top: the run through the centre line, the fuselage
// only (the wing and the tailplane are masked in the trace: they are fitted by their own stations, cited in c130model.js).
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const D = path.dirname(fileURLToPath(import.meta.url)), TOOLS = path.resolve(D, '../..');
const arg = k => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : null; };
const base = arg('--url') || 'http://127.0.0.1:8817/', out = arg('--out') || path.join(TOOLS, 'runs', 'c130fit'); fs.mkdirSync(out, { recursive: true });
if (!process.argv.includes('--nomask')) for (const [v, W, H] of [['side', 1797, 2640], ['top', 2640, 1797]]) execFileSync('node', [path.join(TOOLS, 'blueprint/pageshot.mjs'), base + 'dev/c130-ref.html?ref=' + v + '&mask=1', path.join(out, 'mask-' + v + '.png'), String(W), String(H), '--wait', '1500'], { stdio: 'inherit' });
execFileSync('node', [path.join(TOOLS, 'blueprint/fit.mjs'), path.join(TOOLS, '../game/js/units/air/c130trace.json'), '--side', path.join(out, 'mask-side.png'), '--top', path.join(out, 'mask-top.png'),
  '--length', '29.79', '--runs', 'top', '--json', arg('--json') || path.join(out, 'fit.json')], { stdio: 'inherit' });
