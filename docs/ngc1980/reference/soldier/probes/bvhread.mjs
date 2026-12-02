// usage: node bvhread.mjs file.bvh [start] [stop]  -> joints, frames, frame time, rest offsets, FK: height, root speed, cadence from foot heights
import { readFileSync } from 'node:fs';
const t = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const joints = []; const stack = []; let i = 0;
for (; i < t.length; i++) {
  const l = t[i].trim(); if (l === 'MOTION') break;
  let m;
  if ((m = l.match(/^(ROOT|JOINT)\s+(\S+)/))) { joints.push({ name: m[2], parent: stack.length ? stack[stack.length - 1] : -1, off: [0, 0, 0], ch: [] }); stack.push(joints.length - 1); }
  else if (l.startsWith('End Site')) { joints.push({ name: 'end', parent: stack[stack.length - 1], off: [0, 0, 0], ch: [], end: true }); stack.push(joints.length - 1); }
  else if ((m = l.match(/^OFFSET\s+(\S+)\s+(\S+)\s+(\S+)/))) joints[stack[stack.length - 1]].off = [+m[1], +m[2], +m[3]];
  else if ((m = l.match(/^CHANNELS\s+\d+\s+(.*)/))) joints[stack[stack.length - 1]].ch = m[1].trim().split(/\s+/);
  else if (l === '}') stack.pop();
}
const nf = +t[i + 1].split(':')[1], ft = +t[i + 2].split(':')[1];
const frames = t.slice(i + 3, i + 3 + nf).map(r => r.trim().split(/\s+/).map(Number));
const real = joints.filter(j => !j.end);
console.log('joints', real.length, real.map(j => j.name).join(' '));
console.log('frames', nf, 'frame time', ft, '(', (1 / ft).toFixed(1), 'fps )', 'duration', (nf * ft).toFixed(1), 's', 'channels/frame', frames[0].length);
const rot = (ax, a) => { const c = Math.cos(a), s = Math.sin(a); return ax === 'X' ? [1,0,0,0,c,-s,0,s,c] : ax === 'Y' ? [c,0,s,0,1,0,-s,0,c] : [c,-s,0,s,c,0,0,0,1]; };
const mul = (A, B) => { const C = new Array(9).fill(0); for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) for (let k = 0; k < 3; k++) C[r*3+c] += A[r*3+k] * B[k*3+c]; return C; };
const mv = (A, v) => [A[0]*v[0]+A[1]*v[1]+A[2]*v[2], A[3]*v[0]+A[4]*v[1]+A[5]*v[2], A[6]*v[0]+A[7]*v[1]+A[8]*v[2]];
function fk(fr) { const P = [], R = []; let k = 0;
  for (let j = 0; j < joints.length; j++) { const J = joints[j]; let pos = J.off.slice(), M = [1,0,0,0,1,0,0,0,1];
    for (const c of J.ch) { const v = fr[k++]; if (c.endsWith('position')) pos[{ X: 0, Y: 1, Z: 2 }[c[0]]] = v; else M = mul(M, rot(c[0], v * Math.PI / 180)); }
    if (J.parent < 0) { P[j] = pos; R[j] = M; } else { const o = mv(R[J.parent], J.ch.some(c => c.endsWith('position')) ? pos : J.off); P[j] = [P[J.parent][0] + o[0], P[J.parent][1] + o[1], P[J.parent][2] + o[2]]; R[j] = mul(R[J.parent], M); } }
  return P; }
const a = +(process.argv[3] || 0), b = +(process.argv[4] || nf - 1);
const idx = n => joints.findIndex(j => j.name === n);
const rest = fk(frames[a]); const ys = rest.map(p => p[1]);
console.log('height span at frame', a, (Math.max(...ys) - Math.min(...ys)).toFixed(2), '(units of the file)', 'root offset', JSON.stringify(joints[0].off));
const lf = real.find(j => /left.*(toe|foot)|lefttoe|leftfoot/i.test(j.name))?.name, rf = real.find(j => /right.*(toe|foot)/i.test(j.name))?.name;
const hips = joints[0].name; let dist = 0, prev = null, contactsL = 0, low = false, yl = [];
for (let f = a; f <= b; f++) { const P = fk(frames[f]); const h = P[0]; if (prev) dist += Math.hypot(h[0] - prev[0], h[2] - prev[2]); prev = h; yl.push(P[idx(lf)][1]); }
const ymin = Math.min(...yl), thr = ymin + 0.15 * (Math.max(...yl) - ymin);
for (const y of yl) { if (y < thr && !low) { contactsL++; low = true; } else if (y > thr) low = false; }
const T = (b - a) * ft;
console.log('feet', lf, rf, '| frames', a, '-', b, 'time', T.toFixed(1), 's; root path', dist.toFixed(1), '-> mean speed', (dist / T).toFixed(3), 'units/s; left-foot contacts', contactsL, '-> cadence', (2 * contactsL / T * 60).toFixed(1), 'steps/min; step length', (dist / (2 * contactsL)).toFixed(2));
// refined: speed over 1 s windows (median, p90), contacts = left ankle horizontal speed < 30 cm/s after > 30 cm/s
{ const P = []; for (let f = a; f <= b; f++) P.push(fk(frames[f])); const w = Math.round(1 / ft), sp = [];
  for (let f = 0; f + w < P.length; f += w) sp.push(Math.hypot(P[f + w][0][0] - P[f][0][0], P[f + w][0][2] - P[f][0][2]) / (w * ft));
  sp.sort((x, y) => x - y); const q = p => sp[Math.floor(p * (sp.length - 1))];
  const an = idx(lf.replace('Toe', 'Ankle')); let n = 0, moving = false;
  for (let f = 1; f < P.length; f++) { const v = Math.hypot(P[f][an][0] - P[f - 1][an][0], P[f][an][2] - P[f - 1][an][2]) / ft; if (v > 30) moving = true; else if (v < 30 && moving) { moving = false; n++; } }
  console.log('1 s window root speed: median', q(.5).toFixed(1), 'p90', q(.9).toFixed(1), 'units/s; left-ankle plants', n, '-> cadence', (2 * n / T * 60).toFixed(1), 'steps/min');
  const h = P.map(p => p[0][1]); console.log('hip height mean', (h.reduce((s, x) => s + x, 0) / h.length).toFixed(1), 'range', (Math.max(...h) - Math.min(...h)).toFixed(1)); }
