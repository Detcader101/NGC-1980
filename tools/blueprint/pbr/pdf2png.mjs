// pdf2png.mjs file.pdf page scale out.png : render one page with pdf.js in headless Chrome; page 0 prints the count.
// Needs pdfjs-dist (5.6.205 was used) beside pdf.html as ./pdfjs/ (pdf.min.mjs, pdf.worker.min.mjs, wasm/, standard_fonts/):
// not committed. Run from a folder where puppeteer-core resolves.
// Also writes out.png.txt with the page's text layer.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const puppeteer = (await import(pathToFileURL(createRequire(process.cwd() + '/').resolve('puppeteer-core')).href)).default;
const [pdf, n, scale, out] = process.argv.slice(2);
const here = path.dirname(new URL(import.meta.url).pathname);
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox', '--allow-file-access-from-files'] });
const p = await b.newPage();
await p.goto(pathToFileURL(path.join(here, 'pdf.html')).href);
await p.waitForFunction('window.ready === true');
const r = await p.evaluate((u, n, s) => window.render(u, n, s), pathToFileURL(path.resolve(pdf)).href, +n, +scale);
if (+n === 0) console.log('pages', r.pages);
else { fs.writeFileSync(out, Buffer.from(r.png.split(',')[1], 'base64')); fs.writeFileSync(out + '.txt', r.text); console.log(out, r.w + 'x' + r.h, 'of', r.pages, 'pages; text', r.text.length); }
await b.close();
