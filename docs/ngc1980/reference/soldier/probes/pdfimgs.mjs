// usage: node pdfimgs.mjs file.pdf outdir [maxImages]  -> dumps DCT (JPEG) and reports other image filters
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
const buf = readFileSync(process.argv[2]); const out = process.argv[3]; const max = +(process.argv[4] || 5);
mkdirSync(out, { recursive: true });
const s = buf.toString('latin1'); let n = 0, re = /\/Subtype\s*\/Image/g, m; const filters = {};
while ((m = re.exec(s)) && n < max) {
  const dictStart = s.lastIndexOf('obj', m.index); const st = s.indexOf('stream', m.index);
  const dict = s.slice(dictStart, st); const f = (dict.match(/\/Filter\s*\[?\s*\/(\w+)/) || [])[1] || 'none';
  filters[f] = (filters[f] || 0) + 1;
  const len = +((dict.match(/\/Length\s+(\d+)(?!\s+\d+\s+R)/) || [])[1] || 0);
  let a = st + 6; if (s[a] === '\r') a++; if (s[a] === '\n') a++;
  const b = len ? a + len : s.indexOf('endstream', a);
  const w = (dict.match(/\/Width\s+(\d+)/) || [])[1], h = (dict.match(/\/Height\s+(\d+)/) || [])[1];
  if (f === 'DCTDecode' || f === 'JPXDecode') { writeFileSync(`${out}/img${String(n).padStart(3, '0')}.${f === 'DCTDecode' ? 'jpg' : 'jp2'}`, buf.subarray(a, b)); }
  console.log(n, f, w + 'x' + h, b - a); n++;
}
console.log(filters);
