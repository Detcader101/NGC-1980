#!/usr/bin/env node
// fetch.mjs: downloads CC0 photoscanned models from Poly Haven (polyhaven.com, every asset CC0 1.0) into
// native/tools/models/src/<id>/ (gitignored: the repo ships only what pack.mjs makes of them, in
// native/app/ngc-app/assets/flora/). Per asset: its row of the public list (authors, size), its file listing, and the
// 1k glTF with its .bin and its 1k JPEG maps (diffuse, OpenGL normal, AO-roughness-metal; an alpha map where the
// asset has one). No credentials and nothing about this project or its owner in any request: the User-Agent is a
// generic tool name (keep it so).
//   node native/tools/models/fetch.mjs <id ...>
// The downloads are DATA: pack.mjs reads them with its own code; nothing that comes with them is ever run.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url)), SRC = path.join(HERE, 'src');
const UA = { 'User-Agent': 'texture-tools/1.0' };
const API = 'https://api.polyhaven.com', DL = 'https://dl.polyhaven.org/';
const RES = process.env.RES || '1k';
const ids = process.argv.slice(2);
if (!ids.length) { console.error('usage: node fetch.mjs <id ...>'); process.exit(2); }

const getJson = async url => {
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${r.status} ${r.statusText} for ${url}`);
  return r.json();
};
const getFile = async (url, file) => {
  if (!url.startsWith(DL)) throw new Error('not a Poly Haven download: ' + url);
  if (fs.existsSync(file) && fs.statSync(file).size > 0) { console.log('have', path.relative(HERE, file)); return; }
  process.stdout.write('fetch ' + url + ' ... ');
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${r.status} ${r.statusText} for ${url}`);
  const buf = Buffer.from(await r.arrayBuffer());
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, buf); console.log(Math.round(buf.length / 1024) + ' KB');
};

fs.mkdirSync(SRC, { recursive: true });
const listFile = path.join(SRC, 'list.json');
if (!fs.existsSync(listFile)) fs.writeFileSync(listFile, JSON.stringify(await getJson(`${API}/assets?t=models`)));
const list = JSON.parse(fs.readFileSync(listFile, 'utf8'));
for (const id of ids) {
  if (!/^[a-z0-9_]+$/.test(id) || !list[id]) throw new Error('not in the public model list: ' + id);
  const dir = path.join(SRC, id); fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'asset.json'), JSON.stringify(list[id], null, 1));
  const files = await getJson(`${API}/files/${id}`);
  fs.writeFileSync(path.join(dir, 'files.json'), JSON.stringify(files));
  const g = files.gltf && files.gltf[RES] && files.gltf[RES].gltf;
  if (!g) throw new Error(`${id}: no ${RES} glTF`);
  await getFile(g.url, path.join(dir, `${id}.gltf`));
  for (const [rel, f] of Object.entries(g.include || {})) {
    // (an include's name is a path relative to the glTF: kept inside the asset's folder)
    const file = path.resolve(dir, rel);
    if (!file.startsWith(dir + path.sep)) throw new Error('include outside the folder: ' + rel);
    // the glTF of a resolution lists the maps of other resolutions and formats too: only what it uses
    if (/\.(exr|png)$/.test(rel) && !/_alpha_/.test(rel)) continue;
    if (/_(\d+k)\./.test(rel) && !rel.includes('_' + RES + '.')) continue;
    await getFile(f.url, file);
  }
  // the leaf cut-out: the glTF's diffuse is a JPEG without alpha; the asset's own alpha map (PNG, lossless) beside it
  const al = files.Alpha && files.Alpha[RES] && files.Alpha[RES].png;
  if (al) await getFile(al.url, path.join(dir, 'textures', `${id}_alpha_${RES}.png`));
  // a part's own cut-out (a tree's leaves_alpha, a pine's twig_alpha: their diffuse JPEGs carry none)
  for (const [k, v] of Object.entries(files)) {
    const p = /^[a-z]+_alpha$/.test(k) && v[RES] && v[RES].png;
    if (p) await getFile(p.url, path.join(dir, 'textures', `${id}_${k}_${RES}.png`));
  }
}
console.log('done:', ids.join(' '));
