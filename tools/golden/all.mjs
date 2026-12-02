#!/usr/bin/env node
// Run every golden exporter under tools/golden/<domain>/ and prove each one deterministic by running it twice.
//
//   node tools/golden/all.mjs [filter]      filter: a substring of the exporter path, for example "world/" or "infantry/ballistics"
//
// An exporter prints one "golden <file> cases=<n> bytes=<n> sha256=<hash>" line per file it writes (lib.mjs report()).
// Exit code 1 when an exporter fails, prints no golden line, or its two runs disagree.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const filter = process.argv[2] || '';
const exporters = [];
for (const d of fs.readdirSync(here, { withFileTypes: true }).filter(d => d.isDirectory()).map(d => d.name).sort())
  for (const f of fs.readdirSync(path.join(here, d)).filter(f => f.endsWith('.mjs')).sort())
    if (`${d}/${f}`.includes(filter)) exporters.push(`${d}/${f}`);

let failed = 0, files = 0;
const run = e => execFileSync(process.execPath, [path.join(here, e)], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26 })
  .split('\n').filter(l => l.startsWith('golden ')).sort().join('\n');
for (const e of exporters) {
  const t0 = Date.now();
  try {
    const a = run(e), b = run(e);
    if (!a) throw new Error('no golden line printed');
    if (a !== b) throw new Error(`two runs differ:\n${a}\n---\n${b}`);
    const n = a.split('\n').length; files += n;
    console.log(`PASS ${e}: ${n} file${n > 1 ? 's' : ''}, deterministic, ${((Date.now() - t0) / 1000).toFixed(1)} s`);
  } catch (err) {
    failed++;
    console.log(`FAIL ${e}: ${String(err.stderr || err.message).trim().split('\n').slice(-6).join('\n')}`);
  }
}
console.log(`${exporters.length - failed}/${exporters.length} exporters passed, ${files} golden files`);
process.exit(failed ? 1 : 0);
