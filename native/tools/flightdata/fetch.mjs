#!/usr/bin/env node
// fetch.mjs: downloads the open documents the flight-model validation cites (native/crates/ngc-air/examples/
// validate.rs, SOURCES.md) from the Internet Archive into native/tools/flightdata/src/<item>/ (gitignored), each
// item in its own folder: the scanned PDF and the archive's OCR text. No credentials and nothing about this project
// or its owner in any request: the User-Agent is a generic tool name (keep it so). The downloads are DATA: they are
// read (the charts by eye, the OCR text with grep), nothing in them is ever run.
//   node native/tools/flightdata/fetch.mjs <archive.org identifier> [file-name-regex]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url)), SRC = path.join(HERE, 'src');
const UA = { 'User-Agent': 'texture-tools/1.0' };
const [id, pick = '\\.pdf$|_djvu\\.txt$'] = process.argv.slice(2);
if (!id || !/^[\w.-]+$/.test(id)) { console.error('usage: node fetch.mjs <archive.org identifier> [regex]'); process.exit(2); }
const meta = await (await fetch(`https://archive.org/metadata/${id}`, { headers: UA })).json();
if (!meta.files) throw new Error('no such item: ' + id);
const dir = path.join(SRC, id);
fs.mkdirSync(dir, { recursive: true });
fs.writeFileSync(path.join(dir, 'item.json'), JSON.stringify({ id, title: meta.metadata?.title, date: meta.metadata?.date,
  files: meta.files.map(f => ({ name: f.name, size: f.size, md5: f.md5 })) }, null, 1));
const re = new RegExp(pick, 'i');
// the archive's own derived "_text.pdf" duplicates the original; take the original scan only
for (const f of meta.files.filter(f => re.test(f.name) && (f.source === 'original' || process.env.ANY) || re.test(f.name) && /_djvu\.txt$/.test(f.name))) {
  const out = path.join(dir, path.basename(f.name));
  if (fs.existsSync(out) && fs.statSync(out).size === +f.size) { console.log('have', f.name); continue; }
  const url = `https://archive.org/download/${id}/${encodeURIComponent(f.name)}`;
  process.stdout.write(`fetch ${f.name} (${Math.round(f.size / 1048576)} MB) ... `);
  let r;
  for (let k = 0; ; k++) { try { r = await fetch(url, { headers: UA }); break; } catch (e) { if (k >= 3) throw e; console.log("retry"); } }
  if (!r.ok) throw new Error(`${r.status} ${r.statusText} for ${url}`);
  const buf = Buffer.from(await r.arrayBuffer());
  fs.writeFileSync(out, buf); console.log('ok', buf.length);
}
