#!/usr/bin/env node
// hueyoverhead.mjs - trace TM 55-1520-210-10 fig. 2-5 sheet 3 "Overhead console (typical)" (public domain, HQ DA 1988,
// docs/ngc1980/reference/uh1/tm55-1520-210-10_fig2-5_sheet3_overhead_console.jpg, archive.org page n71) into the
// console table game/js/uh1overhead.json: the two columns of Dzus-railed switch panels (edges refined from hand seeds
// by scanning for the drawn outline) and every switch / knob (centre and size from a circle or box fit to the drawn
// outline, as tools/hueypanel.mjs does for the instrument panel). Scale: the panels are standard 5.75 in (146 mm)
// console panels (MS 25212 width) -> mm per pixel from the traced left column.
// The figure is a plan-view layout (FWD at the top, the pilot's column INST LTG / AC POWER / DC POWER on the right,
// confirmed against fig. 2-5 sheet 1 where the six rheostats sit on the pilot's side).
//   CHROME_PATH=... node hueyoverhead.mjs [--debug out.jpg]
import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url'; import puppeteer from 'puppeteer-core';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const IMG = path.join(ROOT, 'docs/ngc1980/reference/uh1/tm55-1520-210-10_fig2-5_sheet3_overhead_console.jpg');
const dbg = process.argv.includes('--debug') ? process.argv[process.argv.indexOf('--debug') + 1] : null;
// seeds in display pixels of a 1682-wide page; panels [id, x0, y0, x1, y1, title], items [id, kind, x, y, r | [w, h], labels]
const PANELS = [
  ['domeLts', 290, 452, 705, 645, 'DOME LTS'], ['extLts', 290, 655, 705, 815, 'EXT LTS'], ['misc', 290, 825, 705, 1020, 'MISC'],
  ['cabinHeating', 290, 1030, 705, 1240, 'CABIN HEATING'], ['blankL', 290, 1250, 705, 1455, ''], ['nvg', 290, 1465, 705, 1670, 'NVG POSITION LTS'],
  ['instLtg', 795, 452, 1210, 1035, 'INST LTG'], ['acPower', 795, 1045, 1210, 1240, 'AC POWER'], ['dcPower', 795, 1250, 1210, 1555, 'DC POWER'], ['blankR', 795, 1565, 1210, 1670, ''],
];
const ITEMS = [
  ['domeLt', 'rotary', 398, 560, 22, ['FWD', 'WHITE', 'OFF', 'GREEN']], ['pitotHtr', 'toggle', 588, 560, 16, ['HTR', 'OFF', 'PITOT', 'ON']],
  ['posFlash', 'toggle', 375, 740, 14, ['POSITION', 'STEADY', 'FLASH']], ['posBright', 'toggle', 502, 740, 14, ['DIM', 'BRIGHT']], ['antiColl', 'toggle', 622, 740, 14, ['ANTI COLL', 'OFF', 'ON']],
  ['wiperSel', 'toggle', 345, 920, 14, ['WIPER', 'SEL', 'PILOT', 'BOTH', 'CO PILOT']], ['wipers', 'rotary', 485, 920, 60, ['WIPERS', 'HIGH MED LOW OFF PARK']], ['cargoRel', 'toggle', 632, 920, 14, ['CARGO', 'REL', 'OFF', 'ARM']],
  ['bleedAir', 'rotary', 405, 1130, 45, ['BLEED AIR', 'OFF 1 2 3 4']], ['aftOutlet', 'rotary', 575, 1130, 45, ['AFT OUTLET', 'OFF 1 2 3']],
  ['nvgPos', 'rotary', 380, 1600, 30, ['NVG POSITION LTS', 'OFF 1 2 3 4 BRT']],
  ['ltConsole', 'rheostat', 915, 570, 45, ['CONSOLE', 'OFF MED BRT']], ['ltPed', 'rheostat', 1090, 570, 45, ['PED', 'OFF MED BRT']], ['ltSec', 'rheostat', 915, 745, 45, ['SEC', 'OFF MED BRT']],
  ['ltEngine', 'rheostat', 1090, 745, 45, ['ENGINE', 'OFF MED BRT']], ['ltCopilot', 'rheostat', 915, 920, 45, ['COPILOT', 'OFF MED BRT']], ['ltPilot', 'rheostat', 1090, 920, 45, ['PILOT', 'OFF MED BRT']],
  ['acPhase', 'rotary', 905, 1145, 65, ['AC PHASE', 'AB BC CA', 'VM']], ['inv', 'toggle', 1110, 1145, 16, ['INVTR', 'SPARE ON', 'OFF', 'MAIN ON']],
  ['gen', 'guard', 870, 1365, [55, 155], ['MAIN GEN', 'RESET', 'OFF', 'ON']], ['dcVm', 'rotary', 1090, 1340, 70, ['VM', 'BAT MAIN GEN STBY GEN ESS BUS NON-ESS BUS']],
  ['bat', 'toggle', 905, 1505, 16, ['BAT', 'OFF', 'ON']], ['stgen', 'toggle', 970, 1505, 16, ['STARTER GEN', 'START', 'STBY GEN']], ['noness', 'toggle', 1120, 1505, 20, ['NON-ESS BUS', 'MANUAL ON', 'NORMAL ON']],
];
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] }); const p = await b.newPage();
const res = await p.evaluate(async (src, PANELS, ITEMS, wantDbg) => {
  const im = new Image(); im.src = src; await im.decode(); const W = im.width, H = im.height, k = W / 1682;
  const cv = document.createElement('canvas'); cv.width = W; cv.height = H; const cx = cv.getContext('2d'); cx.drawImage(im, 0, 0);
  const d = cx.getImageData(0, 0, W, H).data, dark = (x, y) => x >= 0 && y >= 0 && x < W && y < H && d[(Math.round(y) * W + Math.round(x)) * 4] < 110;
  const dk = (x, y) => dark(x, y) || dark(x + 1, y) || dark(x - 1, y) || dark(x, y + 1) || dark(x, y - 1);
  // panel edges: the darkest long line within +-22 px (display) of the seed edge, measured over the inner 80 % of the span
  const lineScore = (horiz, pos, a0, a1) => { let c = 0, n = 0; for (let t = a0 + (a1 - a0) * 0.1; t <= a1 - (a1 - a0) * 0.1; t += 2) { n++; if (horiz ? dark(t, pos) : dark(pos, t)) c++; } return c / n; };
  const refine = (horiz, seed, a0, a1) => { let best = { s: -1, p: seed }; for (let dp = -22 * k; dp <= 22 * k; dp += 1) { const s = lineScore(horiz, seed + dp, a0, a1); if (s > best.s + 1e-6 || (s > 0.5 && Math.abs(dp) < Math.abs(best.p - seed) && s >= best.s - 0.05)) best = { s, p: seed + dp }; } return best; };
  const panels = PANELS.map(([id, x0, y0, x1, y1, title]) => {
    const X0 = x0 * k, Y0 = y0 * k, X1 = x1 * k, Y1 = y1 * k;
    const t = refine(true, Y0, X0, X1), bt = refine(true, Y1, X0, X1), l = refine(false, X0, Y0, Y1), r = refine(false, X1, Y0, Y1);
    return { id, title, x0: l.p, y0: t.p, x1: r.p, y1: bt.p, fit: +Math.min(t.s, bt.s, l.s, r.s).toFixed(2) };
  });
  const items = ITEMS.map(([id, kind, sx, sy, size, labels]) => {
    const sx0 = sx * k, sy0 = sy * k; let best = { s: -1 };
    if (Array.isArray(size)) {   // box: the guarded switch's outline
      const [w, h] = size;
      for (let dx = -12; dx <= 12; dx += 3) for (let dy = -12; dy <= 12; dy += 3) for (let hw = (w / 2 - 10) * k; hw <= (w / 2 + 10) * k; hw += 2) for (let hh = (h / 2 - 12) * k; hh <= (h / 2 + 12) * k; hh += 2) {
        let c = 0, m = 0; const X = sx0 + dx * k, Y = sy0 + dy * k;
        for (let i = 0; i <= 16; i++) { const u = -hw + 2 * hw * i / 16; m += 2; if (dk(X + u, Y - hh)) c++; if (dk(X + u, Y + hh)) c++; }
        for (let i = 0; i <= 16; i++) { const v = -hh + 2 * hh * i / 16; m += 2; if (dk(X - hw, Y + v)) c++; if (dk(X + hw, Y + v)) c++; }
        const sc = c / m; if (sc > best.s) best = { s: sc, x: X, y: Y, w: 2 * hw, h: 2 * hh };
      }
    } else {   // circle: the bezel / knob skirt / toggle base ring is the largest well-covered circle near the seed
      const r0 = Math.max(4, size * 0.55) * k, r1 = size * 1.4 * k;
      for (let dx = -14; dx <= 14; dx += 2) for (let dy = -14; dy <= 14; dy += 2) for (let r = r0; r <= r1; r += 1) {
        let c = 0; for (let i = 0; i < 64; i++) { const t = i / 64 * Math.PI * 2; if (dk(sx0 + dx * k + Math.cos(t) * r, sy0 + dy * k + Math.sin(t) * r)) c++; }
        const cov = c / 64, sc = cov >= 0.86 ? 10 + r * 0.01 + cov : cov; if (sc > best.s) best = { s: sc, x: sx0 + dx * k, y: sy0 + dy * k, w: 2 * r, h: 2 * r, cov };
      }
    }
    return { id, kind, labels, cx: best.x, cy: best.y, w: best.w, h: best.h, fit: +((best.cov ?? best.s)).toFixed(2) };
  });
  let dbgUrl = null;
  if (wantDbg) { cx.lineWidth = 3; cx.strokeStyle = '#2060ff'; for (const q of panels) cx.strokeRect(q.x0, q.y0, q.x1 - q.x0, q.y1 - q.y0);
    cx.strokeStyle = '#e02020'; for (const o of items) { if (o.kind === 'guard') cx.strokeRect(o.cx - o.w / 2, o.cy - o.h / 2, o.w, o.h); else { cx.beginPath(); cx.arc(o.cx, o.cy, o.w / 2, 0, Math.PI * 2); cx.stroke(); } }
    dbgUrl = cv.toDataURL('image/jpeg', 0.8); }
  return { W, H, k, panels, items, dbgUrl };
}, 'data:image/jpeg;base64,' + fs.readFileSync(IMG).toString('base64'), PANELS, ITEMS, !!dbg);
await b.close();
if (dbg) fs.writeFileSync(dbg, Buffer.from(res.dbgUrl.split(',')[1], 'base64'));
// scale: the left column's traced width = 146 mm; origin x on the console centre line (midway between the columns),
// y = mm aft of the panels' forward edge (the figure's top)
const L = res.panels[0], R = res.panels[6], pxPerMm = (L.x1 - L.x0) / 146;
const xc = (L.x1 + R.x0) / 2, yTop = Math.min(L.y0, R.y0);
const X = px => +((px - xc) / pxPerMm).toFixed(1), Y = py => +((py - yTop) / pxPerMm).toFixed(1), S = px => +(px / pxPerMm).toFixed(1);
const table = {
  source: 'TM 55-1520-210-10 (HQ DA, 1988) fig. 2-5 Overhead console (typical), sheet 3 of 3, public domain; traced by tools/hueyoverhead.mjs',
  units: 'console millimetres: x right (pilot side), y aft of the panels\' forward edge; plan-view layout (FWD at the top of the figure)',
  scale: { pxPerMm: +pxPerMm.toFixed(4), from: 'left column panel width = 5.75 in (146 mm) console panel' },
  panels: res.panels.map(q => ({ id: q.id, title: q.title, x0: X(q.x0), y0: Y(q.y0), x1: X(q.x1), y1: Y(q.y1), fit: q.fit })),
  items: res.items.map(o => ({ id: o.id, kind: o.kind, labels: o.labels, x: X(o.cx), y: Y(o.cy), w: S(o.w), h: S(o.h), fit: o.fit })),
};
fs.writeFileSync(path.join(ROOT, 'game/js/uh1overhead.json'), JSON.stringify(table, null, 0));
fs.writeFileSync(path.join(ROOT, 'game/js/uh1overhead.js'), '// generated by tools/hueyoverhead.mjs from TM 55-1520-210-10 fig. 2-5 sheet 3 (public domain); see uh1overhead.json\nexport const UH1_OVERHEAD = ' + JSON.stringify(table) + ';\n');
console.log('px/mm', pxPerMm.toFixed(3)); for (const q of table.panels) console.log('panel', q.id, q.x0, q.y0, q.x1, q.y1, q.fit); for (const i of table.items) console.log(i.id, i.kind, i.x, i.y, i.w, i.h, i.fit);
