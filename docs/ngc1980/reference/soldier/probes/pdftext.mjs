// usage: node pdftext.mjs file.pdf [firstPage] [lastPage]  -> page text to stdout
import { readFileSync } from 'node:fs';
const P = '/mnt/c/Users/jayjay/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/pdfjs-dist/legacy/build/pdf.mjs';
globalThis.DOMMatrix ??= class { constructor(){ this.a=1;this.b=0;this.c=0;this.d=1;this.e=0;this.f=0; } multiplySelf(){return this} preMultiplySelf(){return this} translate(){return this} scale(){return this} invertSelf(){return this} };
globalThis.ImageData ??= class {}; globalThis.Path2D ??= class {};
const pdfjs = await import(P);
const data = new Uint8Array(readFileSync(process.argv[2]));
const doc = await pdfjs.getDocument({ data, isEvalSupported: false, disableFontFace: true, verbosity: 0 }).promise;
const a = +(process.argv[3] || 1), b = Math.min(doc.numPages, +(process.argv[4] || doc.numPages));
console.log(`#pages ${doc.numPages}`);
for (let i = a; i <= b; i++) {
  const p = await doc.getPage(i); const tc = await p.getTextContent();
  let s = '', y = null;
  for (const it of tc.items) { const yy = it.transform?.[5]; if (y !== null && Math.abs(yy - y) > 2) s += '\n'; s += it.str; y = yy; }
  console.log(`\n=== page ${i}\n${s}`);
}
