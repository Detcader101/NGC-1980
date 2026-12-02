#!/usr/bin/env node
// fetch.mjs: downloads the reference recordings listed in refs.mjs from Wikimedia Commons into
// native/tools/audio/src/ref/ (gitignored), with each file's licence, author and date from the Commons API in
// src/ref/<id>.json. The files are data: nothing in that folder is ever run. The User-Agent is a generic tool name
// and nothing about this project or its owner is in any request: keep it so. Requests are spaced (the API limits
// clients that hurry).
//   node native/tools/audio/fetch.mjs [id ...]        (default: every reference in refs.mjs)
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { REFS } from './refs.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url)), DIR = path.join(HERE, 'src', 'ref');
const UA = { 'User-Agent': 'texture-tools/1.0' };
const sleep = ms => new Promise(r => setTimeout(r, ms));
fs.mkdirSync(DIR, { recursive: true });
const want = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(REFS);
for (const id of want) {
  const ref = REFS[id];
  if (!ref) throw new Error('unknown reference ' + id);
  const meta = path.join(DIR, id + '.json');
  let info;
  if (fs.existsSync(meta)) info = JSON.parse(fs.readFileSync(meta, 'utf8'));
  else {
    const q = 'https://commons.wikimedia.org/w/api.php?action=query&format=json&prop=imageinfo&iiprop=url|size|mime|extmetadata'
      + '&iiextmetadatafilter=LicenseShortName|Artist|Credit|DateTimeOriginal|ImageDescription&titles=' + encodeURIComponent(ref.title);
    const r = await fetch(q, { headers: UA });
    if (!r.ok) throw new Error(`${r.status} for the API (${id})`);
    const page = Object.values((await r.json()).query.pages)[0];
    if (!page.imageinfo) throw new Error('no such file: ' + ref.title);
    const ii = page.imageinfo[0], em = ii.extmetadata || {};
    const strip = v => (v?.value || '').replace(/<[^>]*>/g, '').replace(/\s+/g, ' ').trim();
    info = {
      id, title: ref.title, page: ii.descriptionurl, url: ii.url, mime: ii.mime, bytes: ii.size,
      licence: strip(em.LicenseShortName), artist: strip(em.Artist), credit: strip(em.Credit),
      date: strip(em.DateTimeOriginal), description: strip(em.ImageDescription).slice(0, 400),
    };
    fs.writeFileSync(meta, JSON.stringify(info, null, 1));
    await sleep(4000);
  }
  const ext = path.extname(new URL(info.url).pathname).toLowerCase();
  const file = path.join(DIR, id + ext);
  if (fs.existsSync(file) && fs.statSync(file).size === info.bytes) { console.log('have', id, info.licence); continue; }
  process.stdout.write(`fetch ${id} (${(info.bytes / 1e6).toFixed(1)} MB, ${info.licence}) ... `);
  const r = await fetch(info.url, { headers: UA });
  if (!r.ok) throw new Error(`${r.status} ${r.statusText} for ${info.url}`);
  const buf = Buffer.from(await r.arrayBuffer());
  fs.writeFileSync(file, buf);
  console.log('ok');
  await sleep(4000);
}
