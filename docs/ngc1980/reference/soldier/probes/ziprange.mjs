// usage: node ziprange.mjs URL list            -> lists members via HTTP range requests
//        node ziprange.mjs URL get NAME OUTFILE -> fetches one member (deflate) and writes it
import { writeFileSync } from 'node:fs'; import { inflateRawSync } from 'node:zlib';
const [url, cmd, name, out] = process.argv.slice(2); const H = { 'User-Agent': 'texture-tools/1.0' };
const rng = async (a, b) => { const r = await fetch(url, { headers: { ...H, Range: `bytes=${a}-${b}` }, redirect: 'follow' }); if (r.status !== 206) throw new Error('status ' + r.status); return Buffer.from(await r.arrayBuffer()); };
const head = await fetch(url, { method: 'HEAD', headers: H, redirect: 'follow' }); const size = +head.headers.get('content-length');
const tail = await rng(size - 70000, size - 1);
let e = tail.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06])); let cdOff = tail.readUInt32LE(e + 16), cdSize = tail.readUInt32LE(e + 12), cnt = tail.readUInt16LE(e + 10);
const z64 = tail.lastIndexOf(Buffer.from([0x50, 0x4b, 0x06, 0x06]));
if (z64 >= 0) { cdSize = Number(tail.readBigUInt64LE(z64 + 40)); cdOff = Number(tail.readBigUInt64LE(z64 + 48)); cnt = Number(tail.readBigUInt64LE(z64 + 32)); }
const cd = await rng(cdOff, cdOff + cdSize - 1); const ents = []; let p = 0;
for (let i = 0; i < cnt; i++) {
  const meth = cd.readUInt16LE(p + 10); let csz = cd.readUInt32LE(p + 20), usz = cd.readUInt32LE(p + 24); const nl = cd.readUInt16LE(p + 28), xl = cd.readUInt16LE(p + 30), cl = cd.readUInt16LE(p + 32); let lho = cd.readUInt32LE(p + 42);
  const nm = cd.subarray(p + 46, p + 46 + nl).toString(); let x = p + 46 + nl; const xe = x + xl;
  while (x < xe) { const id = cd.readUInt16LE(x), l = cd.readUInt16LE(x + 2); if (id === 1) { let q = x + 4; if (usz === 0xffffffff) { usz = Number(cd.readBigUInt64LE(q)); q += 8; } if (csz === 0xffffffff) { csz = Number(cd.readBigUInt64LE(q)); q += 8; } if (lho === 0xffffffff) { lho = Number(cd.readBigUInt64LE(q)); } } x += 4 + l; }
  ents.push({ nm, meth, csz, usz, lho }); p = xe + cl;
}
if (cmd === 'list') { console.log('size', size, 'entries', ents.length); for (const e of ents) console.log(e.usz, e.nm); }
else { const en = ents.find(e => e.nm === name); const lh = await rng(en.lho, en.lho + 29); const off = en.lho + 30 + lh.readUInt16LE(26) + lh.readUInt16LE(28);
  const data = await rng(off, off + en.csz - 1); writeFileSync(out, en.meth === 8 ? inflateRawSync(data) : data); console.log('wrote', out, en.usz); }
