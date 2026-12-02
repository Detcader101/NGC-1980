// overlay.mjs (ngc/look-carrier): the deck plan overlay - the PD 1970 CV-41 deck plan with the ALBATROSS's flight-deck
// outline (deckEdge, mirrored in deckfit.mjs) drawn over it in the plan's own pixels (K = 126/836 m per px, row 110 =
// centreline), the angled deck's centreline and edges, the wires and catapult 1.
//   CHROME_PATH=... node blueprint/cv41/overlay.mjs out.png
import fs from 'node:fs'; import puppeteer from 'puppeteer-core';
import { cv41Edge } from '../../../game/js/units/naval/cv41plan.js';
const K = 126 / 836, X0 = 18, ROW0 = 110, A = 13.5 * Math.PI / 180, T = Math.tan(A);
const half = z => (z > 60 || z < -66) ? 0 : z >= -40 ? 14 : 4 + 10 * Math.sqrt(Math.max(0, (z + 66) / 26));
const edge = z => { const h = half(z); let xp = -h; if (z >= -25 && z <= 22) xp = Math.min(xp, cv41Edge(z)[0]); return [xp, h]; };
const P = (x, z) => [X0 + (z + 66) / K, ROW0 - x / K];   // game (x, z) -> plan px
const st = [], pt = []; for (let z = 60; z >= -66; z -= 0.5) { const e = edge(z); if (!half(z)) continue; st.push(P(e[1], z)); pt.push(P(e[0], z)); }
const outline = [...st, ...pt.reverse()];
const lineAt = (u, z) => (-2.5 + (z - 35) * T) + u / Math.cos(A);   // angled deck: centreline x at z (+ u across)
const lines = [[0, '#ff2020', [8, 6]], [-6, '#ff2020', []], [6, '#ff2020', []]].map(([u, c, d]) => ({ c, d, pts: [P(lineAt(u, 60), 60), P(lineAt(u, -24), -24)] }));
const wires = [44, 39.5, 35, 30.5].map(v => { const cx = -2.5 + (v - 35) * Math.sin(A), cz = 35 + (v - 35) * Math.cos(A), u = 6.4; return [P(cx - u * Math.cos(A), cz + u * Math.sin(A)), P(cx + u * Math.cos(A), cz - u * Math.sin(A))]; });
const b = await puppeteer.launch({ executablePath: process.env.CHROME_PATH, args: ['--no-sandbox'] }); const p = await b.newPage();
const url = await p.evaluate(async (src, outline, lines, wires, cat) => {
  const im = new Image(); im.src = src; await im.decode(); const S = 2, c = document.createElement('canvas'); c.width = im.width * S; c.height = im.height * S + 40; const x = c.getContext('2d');
  x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); x.drawImage(im, 0, 0, im.width * S, im.height * S); x.scale(S, S);
  x.fillStyle = 'rgba(30,120,255,0.18)'; x.strokeStyle = 'rgba(20,90,255,0.95)'; x.lineWidth = 1.2; x.beginPath(); outline.forEach(([a, b], i) => i ? x.lineTo(a, b) : x.moveTo(a, b)); x.closePath(); x.fill(); x.stroke();
  for (const L of lines) { x.strokeStyle = L.c; x.setLineDash(L.d); x.lineWidth = 1; x.beginPath(); x.moveTo(...L.pts[0]); x.lineTo(...L.pts[1]); x.stroke(); } x.setLineDash([]);
  x.strokeStyle = '#ff8a00'; for (const [a, b2] of wires) { x.beginPath(); x.moveTo(...a); x.lineTo(...b2); x.stroke(); }
  x.strokeStyle = '#00a040'; x.lineWidth = 1.5; x.beginPath(); x.moveTo(...cat[0]); x.lineTo(...cat[1]); x.stroke();
  x.fillStyle = '#111'; x.font = '9px monospace'; x.fillText('black: USS Midway (CVA-41) deck plan 1970, US Navy (PD). blue: ALBATROSS flight deck (game). red: angled deck centreline / landing area edges. orange: wires. green: cat 1', 4, im.height + 12);
  return c.toDataURL('image/png'); }, 'data:image/png;base64,' + fs.readFileSync(new URL('../../../docs/ngc1980/reference/carrier/cv41-deckplan-1970.png', import.meta.url)).toString('base64'), outline, lines, wires, [P(-2.5, -6), P(-2.5, -50)]);
fs.writeFileSync(process.argv[2], Buffer.from(url.split(',')[1], 'base64')); await b.close(); console.log('wrote', process.argv[2]);
