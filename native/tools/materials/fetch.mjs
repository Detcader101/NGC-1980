#!/usr/bin/env node
// fetch.mjs (from the JS branch ngc/look-materials, for the native program): downloads the CC0 photoscan sources listed in sets.mjs from Poly Haven into
// native/tools/materials/src/<id>/ (gitignored: the repo ships only the packed files in native/app/ngc-app/assets/materials/, see
// pack.mjs). Poly Haven (polyhaven.com) publishes every texture under CC0 1.0; the 1k PNG maps are fetched by their
// public download URLs (dl.polyhaven.org). No credentials and nothing about this project or its owner in the request
// (the User-Agent is a generic tool name: keep it so).
//   node native/tools/materials/fetch.mjs [id ...]        (default: every set in sets.mjs)
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { SETS, MAPS, POLYHAVEN } from './sets.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url)), SRC = path.join(HERE, 'src');
const want = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(SETS);
for (const id of want) {
  if (!SETS[id]) throw new Error('unknown set ' + id + ' (add it to sets.mjs first)');
  const dir = path.join(SRC, id); fs.mkdirSync(dir, { recursive: true });
  for (const map of [...MAPS, ...(SETS[id].rough ? [SETS[id].rough] : [])]) {
    const file = path.join(dir, `${id}_${map}_1k.png`);
    if (fs.existsSync(file) && fs.statSync(file).size > 1000) { console.log('have', path.relative(HERE, file)); continue; }
    const url = `${POLYHAVEN}/${id}/${id}_${map}_1k.png`;
    process.stdout.write('fetch ' + url + ' ... ');
    const r = await fetch(url, { headers: { 'User-Agent': 'texture-tools/1.0' } });
    if (!r.ok) throw new Error(`${r.status} ${r.statusText} for ${url}`);
    const buf = Buffer.from(await r.arrayBuffer());
    if (buf.subarray(0, 8).toString('hex') !== '89504e470d0a1a0a') throw new Error('not a PNG: ' + url);
    fs.writeFileSync(file, buf); console.log(Math.round(buf.length / 1024) + ' KB');
  }
}
console.log('done:', want.join(' '));
