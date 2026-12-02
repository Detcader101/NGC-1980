// unzip.mjs archive.zip [outdir] [filter-substring...]: list (no outdir) or extract entries (stored / deflate) into
// outdir, flattening paths to safe names (no '..', no absolute paths).
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
const [zipPath, outDir, ...filters] = process.argv.slice(2);
const fd = fs.openSync(zipPath, 'r'), size = fs.fstatSync(fd).size;
const tail = Buffer.alloc(Math.min(size, 70000)); fs.readSync(fd, tail, 0, tail.length, size - tail.length);
let e = -1; for (let i = tail.length - 22; i >= 0; i--) if (tail.readUInt32LE(i) === 0x06054b50) { e = i; break; }
let cdSize = tail.readUInt32LE(e + 12), cdOff = tail.readUInt32LE(e + 16), n = tail.readUInt16LE(e + 10);
const cd = Buffer.alloc(cdSize); fs.readSync(fd, cd, 0, cdSize, cdOff);
let p = 0;
for (let k = 0; k < n; k++) {
  const method = cd.readUInt16LE(p + 10), csize = cd.readUInt32LE(p + 20), usize = cd.readUInt32LE(p + 24);
  const fl = cd.readUInt16LE(p + 28), xl = cd.readUInt16LE(p + 30), cl = cd.readUInt16LE(p + 32), lho = cd.readUInt32LE(p + 42);
  const name = cd.slice(p + 46, p + 46 + fl).toString('utf8'); p += 46 + fl + xl + cl;
  if (filters.length && !filters.some(f => name.toLowerCase().includes(f.toLowerCase()))) continue;
  if (!outDir) { console.log(usize, name); continue; }
  if (name.endsWith('/')) continue;
  const lh = Buffer.alloc(30); fs.readSync(fd, lh, 0, 30, lho);
  const data = Buffer.alloc(csize); fs.readSync(fd, data, 0, csize, lho + 30 + lh.readUInt16LE(26) + lh.readUInt16LE(28));
  const out = method === 0 ? data : zlib.inflateRawSync(data);
  const safe = name.replace(/[\\/]+/g, '__').replace(/\.\.+/g, '.').replace(/[^\w.\- ,()]/g, '_');
  fs.writeFileSync(path.join(outDir, safe), out); console.log('x', out.length, safe);
}
