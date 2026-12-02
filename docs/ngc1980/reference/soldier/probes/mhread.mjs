// read MakeHuman base.obj + default.mhskel + weights: counts, groups, scale, bone list
import { readFileSync } from 'node:fs';
const dir = process.argv[2];
const obj = readFileSync(dir + '/base.obj', 'utf8').split('\n');
let v = [], f = { 3: 0, 4: 0, other: 0 }, vt = 0, groups = new Map(), g = '', uvFaces = 0;
for (const l of obj) {
  if (l.startsWith('v ')) v.push(l.split(/\s+/).slice(1, 4).map(Number));
  else if (l.startsWith('vt ')) vt++;
  else if (l.startsWith('g ')) { g = l.slice(2).trim(); if (!groups.has(g)) groups.set(g, 0); }
  else if (l.startsWith('f ')) { const n = l.trim().split(/\s+/).length - 1; f[n === 3 || n === 4 ? n : 'other']++; groups.set(g, (groups.get(g) || 0) + 1); }
}
const bb = [0, 1, 2].map(i => [Math.min(...v.map(p => p[i])), Math.max(...v.map(p => p[i]))]);
console.log('vertices', v.length, 'uv', vt, 'faces', f, 'tris if triangulated', f[3] + 2 * f[4]);
console.log('bbox x', bb[0], 'y', bb[1], 'z', bb[2], 'height', (bb[1][1] - bb[1][0]).toFixed(3));
console.log('groups', groups.size, [...groups].slice(0, 400).map(([k, n]) => k + ':' + n).join(' '));
const sk = JSON.parse(readFileSync(dir + '/default.mhskel', 'utf8'));
const bones = Object.keys(sk.bones);
console.log('skeleton name', sk.name, 'version', sk.version, 'license', sk.license, 'bones', bones.length);
console.log('bones', bones.join(' '));
const W = JSON.parse(readFileSync(dir + '/default_weights.mhw', 'utf8').replace(/,\s*([}\]])/g, '$1'));
const per = new Map(); for (const [b, a] of Object.entries(W.weights)) for (const [i] of a) per.set(i, (per.get(i) || 0) + 1);
const hist = {}; for (const n of per.values()) hist[n] = (hist[n] || 0) + 1;
console.log('weighted bones', Object.keys(W.weights).length, 'vertices weighted', per.size, 'influences per vertex histogram', JSON.stringify(hist));
