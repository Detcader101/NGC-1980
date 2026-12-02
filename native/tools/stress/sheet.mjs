#!/usr/bin/env node
// The edge-case sheets' contact sheets: node sheet.mjs <unit> [set ...]
// Joins the pictures sheet.sh took (%USERPROFILE%\<NGC_DEST>\shots\<unit>--<set>--<view>.png) into one JPEG a set,
// each picture with its name, its caption (the .views file) and, under it, what is wrong in it (<unit>.notes: lines
// `<set>/<view>: text`), into docs/ngc1980/evidence/native-edge/<unit>-<set>.jpg. The `lod` set's distant views
// (`at...`) get an enlargement beside them. Drawn by headless Chrome (CHROME_PATH, default the WSL wrapper of
// headless-chrome-wsl; puppeteer-core from PUPPETEER_DIR, default the repository's tools/node_modules).
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { parse, shotName } from './views.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../../..');
const DEST = process.env.NGC_DEST || 'NGC-1980-edge';
const LIN = process.env.NGC_LINHOME || '/mnt/c/Users/jayjay';
const shots = path.join(LIN, DEST, 'shots');
const out = process.env.EDGE_OUT || path.join(repo, 'docs/ngc1980/evidence/native-edge');
const req = createRequire(path.join(process.env.PUPPETEER_DIR || '/home/jayjay/thrust-zarch/tools', 'x.js'));
const puppeteer = req('puppeteer-core');

const TITLES = {
  turn: 'turnaround at 1.5 lengths: eye height, and from above',
  close: 'close views: what a player looks at',
  move: 'moving parts at both ends of their travel; the states that stress the model',
  lod: 'levels of detail: at their distances in a 1080p frame (60 deg vertical), enlarged, and side by side close up',
  seat: 'from the seats: the eye points, ahead and down (75 deg vertical)',
  ref: 'beside the reference: the blueprint fit overlays and dated photographs, and renders from about their angles',
  owed: 'pictures owed by earlier passes (their cameras, their units)',
};

function notes(unit) {
  const f = path.join(here, `${unit}.notes`);
  const m = new Map();
  if (!fs.existsSync(f)) return m;
  let key = null;
  for (const line of fs.readFileSync(f, 'utf8').split('\n')) {
    const k = line.match(/^([a-z0-9-]+\/[a-z0-9-]+):\s*(.*)$/);
    if (k) { key = k[1]; m.set(key, k[2]); } else if (key && line.trim() && !line.startsWith('#')) m.set(key, m.get(key) + ' ' + line.trim());
  }
  return m;
}

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');

async function main() {
  const [unit, ...sets] = process.argv.slice(2);
  const u = parse(unit);
  const nt = notes(unit);
  const want = sets.length ? sets : [...new Set(u.views.map((v) => v.set))];
  fs.mkdirSync(out, { recursive: true });
  const browser = await puppeteer.launch({
    executablePath: process.env.CHROME_PATH || '/home/jayjay/.cache/chs/chrome.sh',
    args: ['--allow-file-access-from-files', '--no-sandbox'],
  });
  try {
    for (const set of want) {
      const vs = u.views.filter((v) => v.set === set);
      const cells = [];
      let have = 0;
      for (const v of vs) {
        const f = v.cam[0] === 'file' ? path.join(repo, v.cam[1]) : path.join(shots, shotName(u, v));
        const ok = fs.existsSync(f);
        have += ok;
        const note = nt.get(`${set}/${v.view}`);
        const img = ok ? `<div class="pic"><img src="file://${f}"></div>` : `<div class="pic missing">not taken</div>`;
        cells.push(`<div class="cell">${img}<div class="cap"><b>${esc(v.view)}</b> ${esc(v.caption)} <i>[${esc(v.state)}]</i></div>${note ? `<div class="note">${esc(note)}</div>` : ''}</div>`);
        // a distant view's enlargement: the model is at the frame's centre; the crop is ~1.6 lengths tall
        const m = set === 'lod' && /^at/.test(v.view) && v.cam[0] === 'g' ? Math.hypot(v.cam[1] - v.cam[4], v.cam[2] - v.cam[5], v.cam[3] - v.cam[6]) : 0;
        if (ok && m) {
          const k = Math.max(1, Math.min(24, (m * 1.1547) / (u.length * 1.6)));
          cells.push(`<div class="cell"><div class="pic"><img src="file://${f}" style="transform: scale(${k.toFixed(2)}); image-rendering: auto"></div><div class="cap"><b>${esc(v.view)}</b> enlarged ${k.toFixed(1)} x</div></div>`);
        }
      }
      if (!have) { console.log(`sheet: ${unit} ${set}: no pictures yet`); continue; }
      const cols = set === 'turn' ? 4 : 3;
      const html = `<!doctype html><meta charset="utf-8"><style>
        body { margin: 0; padding: 14px; background: #1c1d1f; color: #e8e6e1; font: 15px/1.3 'DejaVu Sans', sans-serif; width: ${cols * 640 + (cols - 1) * 10}px; }
        h1 { font-size: 22px; margin: 0 0 10px; } h1 span { font-weight: normal; color: #a9a59c; font-size: 16px; }
        .grid { display: grid; grid-template-columns: repeat(${cols}, 640px); gap: 10px; }
        .pic { width: 640px; height: 360px; overflow: hidden; background: #000; display: flex; align-items: center; justify-content: center; }
        .pic img { width: 640px; height: 360px; display: block; }
        .missing { color: #777; }
        .cap { margin-top: 4px; } .cap i { color: #8f8b82; font-style: normal; font-size: 13px; }
        .note { margin-top: 3px; color: #ffb36b; font-size: 14px; }
      </style><h1>${esc(unit.toUpperCase())}: ${esc(TITLES[set] || set)} <span>(${have} of ${vs.length} taken; the program's showcase, ${new Date().toISOString().slice(0, 10)})</span></h1>
      <div class="grid">${cells.join('\n')}</div>`;
      const tmp = path.join(out, `.${unit}-${set}.html`);
      fs.writeFileSync(tmp, html);
      const page = await browser.newPage();
      await page.setViewport({ width: cols * 640 + (cols - 1) * 10 + 28, height: 800 });
      await page.goto(`file://${tmp}`, { waitUntil: 'load' });
      const file = path.join(out, `${unit}-${set}.jpg`);
      await page.screenshot({ path: file, type: 'jpeg', quality: 70, fullPage: true });
      await page.close();
      fs.unlinkSync(tmp);
      console.log(`sheet: ${file} (${have} of ${vs.length})`);
    }
  } finally {
    await browser.close();
  }
}

main().catch((e) => { console.error(e); process.exit(1); });
