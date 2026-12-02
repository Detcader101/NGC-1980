#!/usr/bin/env node
// table.mjs: analyze.mjs over every WAV of a lab run (or of the references), as one Markdown table.
//
//   node native/tools/audio/table.mjs <dir> [--png <dir>] [--seg name=start:dur ...] [--blade name=hz ...]
//
// The blade rate for the modulation columns: --blade, else 10.8 Hz for heli-* (the UH-1H), 13.2 Hz for ch46-*.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const dir = args[0];
const pngDir = args.includes('--png') ? args[args.indexOf('--png') + 1] : null;
const many = k => args.flatMap((a, i) => (a === '--' + k ? [args[i + 1]] : [])).map(s => s.split('=')).reduce((o, [n, v]) => ({ ...o, [n]: v }), {});
const segs = many('seg'), blades = many('blade');
const jsonl = path.join(dir, 'table.jsonl');
fs.rmSync(jsonl, { force: true });
if (pngDir) fs.mkdirSync(pngDir, { recursive: true });
const files = fs.readdirSync(dir).filter(f => f.endsWith('.wav')).sort();
for (const f of files) {
  const name = f.replace(/\.wav$/, '');
  const a = [path.join(HERE, 'analyze.mjs'), path.join(dir, f), '--name', name, '--jsonl', jsonl];
  const blade = blades[name] || (name.startsWith('heli') || name.startsWith('uh1') ? '10.8' : name.startsWith('ch46') ? '13.2' : null);
  if (blade) a.push('--blade', blade);
  if (segs[name]) { const [s, d] = segs[name].split(':'); a.push('--start', s, '--dur', d); }
  if (pngDir) a.push('--png', path.join(pngDir, name + '.png'));
  execFileSync('node', a, { stdio: ['ignore', 'ignore', 'inherit'] });
}
const f1 = v => (Number.isFinite(v) ? v.toFixed(1) : v === Infinity ? '-' : String(v));
const f2 = v => (Number.isFinite(v) ? v.toFixed(2) : '-');
console.log('| Sound | Peak dBFS | RMS dBFS | Crest dB | LUFS (max) | Bands 20-60 / 60-250 / 250-2k / 2k-8k / 8k+ Hz, dB re the whole | Decay -20 dB, s | Modulation: largest (Hz), air band | at blade rate x1/x2/x3 (air) |');
console.log('|---|---|---|---|---|---|---|---|---|');
for (const line of fs.readFileSync(jsonl, 'utf8').trim().split('\n')) {
  const r = JSON.parse(line);
  const seg = segs[r.name] ? ` (${segs[r.name]})` : '';
  console.log(`| ${r.name}${seg} | ${f1(r.peak)} | ${f1(r.rms)} | ${f1(r.crest)} | ${f1(r.lufs)} (${f1(r.momentaryMax)}) | ${r.share.map(v => f1(10 * Math.log10(v))).join(' / ')} | ${f2(r.decay20)} | ${f2(r.mod.air.peak)} at ${f1(r.mod.air.peakHz)} | ${r.mod.blade ? r.mod.blade.air.map(f2).join(' / ') : ''} |`);
}
