#!/usr/bin/env node
// The linked claim, end to end: what the viewer folded for tick N is what the session composed for tick N, and the
// actions it showed are the record's, at their ticks.
//
//   node check.mjs --dump <view.mjs --dump file> --fulls <examples/watch --fulls file> [--record <record>]
//
// `fulls`: for every snapshot the session took, `tick<TAB>canonical(content)` (Rust, ngc_arena::watch::canonical).
// `dump`: for every frame the viewer folded, `F<TAB>seq<TAB>canon(folded)` (feed.mjs), and `A<TAB>tick<TAB>line` for
// every action document. Exit 1 on any difference.

import fs from 'node:fs';

const argv = process.argv.slice(2);
const val = (f) => {
  const i = argv.indexOf(f);
  return i >= 0 ? argv[i + 1] : undefined;
};
const fulls = new Map();
for (const l of fs.readFileSync(val('--fulls'), 'utf8').split('\n')) {
  if (!l) continue;
  const i = l.indexOf('\t');
  fulls.set(l.slice(0, i), l.slice(i + 1));
}
let frames = 0;
let same = 0;
let missing = 0;
const bad = [];
const acts = [];
for (const l of fs.readFileSync(val('--dump'), 'utf8').split('\n')) {
  if (!l) continue;
  const [k, n, ...rest] = l.split('\t');
  const body = rest.join('\t');
  if (k === 'F') {
    frames++;
    const f = fulls.get(n);
    if (f === undefined) missing++;
    else if (f === body) same++;
    else if (bad.length < 3) bad.push(`tick ${n}:\n  session ${f}\n  viewer  ${body}`);
    else bad.push(null);
  } else if (k === 'A') acts.push([Number(n), body]);
}
console.log(
  `frames folded by the viewer: ${frames}; the same as the session's composition of that tick: ${same}; different: ${bad.length}; tick not in the session's list: ${missing}`,
);
for (const b of bad.filter(Boolean)) console.log(b);
let actOk = true;
if (val('--record')) {
  const rec = fs
    .readFileSync(val('--record'), 'utf8')
    .split('\n')
    .slice(1)
    .filter(Boolean)
    .map((l) => {
      const i = l.indexOf('\t');
      return [Number(l.slice(0, i)), l.slice(i + 1)];
    });
  // the viewer sees the actions from the tick it joined: they must be the record's from there on, in order
  const start = acts.length ? rec.findIndex((r) => r[0] === acts[0][0] && r[1] === acts[0][1]) : 0;
  let k = 0;
  for (; k < acts.length; k++) {
    const r = rec[start + k];
    if (!r || r[0] !== acts[k][0] || r[1] !== acts[k][1]) {
      actOk = false;
      console.log(`action ${k}: viewer tick ${acts[k][0]} ${acts[k][1]}; record ${r ? `${r[0]} ${r[1]}` : 'none'}`);
      break;
    }
  }
  console.log(
    `actions shown: ${acts.length}; ${actOk && start >= 0 ? `each the record's line at its tick (record lines ${start}..${start + acts.length - 1} of ${rec.length})` : 'NOT the record'}`,
  );
  actOk &&= start >= 0;
}
process.exit(bad.length || missing || !actOk || frames === 0 ? 1 : 0);
