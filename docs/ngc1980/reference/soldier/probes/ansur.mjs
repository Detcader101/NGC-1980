import { readFileSync } from 'node:fs';
const rows = readFileSync(process.argv[2], 'utf8').replace(/^﻿/, '').trim().split(/\r?\n/).map(l => l.split(','));
const H = rows.shift();
const want = ['STATURE','WEIGHT','ACROMION_HT','AXILLA_HT','CERVIC_HT','SUPRASTERNALE_HT','CHEST_HT','WAIST_HT_NATURAL','ILIOCRISTALE_HT','TROCHANTERION_HT','CROTCH_HT','PATELLA-MID_HT','LATERAL_FEMORAL_EPICONDYLE_HT','LATERAL-MALLEOUS_HT','BIACROMIAL_BRTH','BIDELTOID_BRTH','CHEST_BRTH','CHEST_DEPTH','CHEST_CIRC','WAIST_CIRC_NATURAL','HIP_BRTH','BUTTOCK_CIRC','NECK_CIRC-BASE','HEAD_CIRC','HEAD_LNTH','HEAD_BRTH','ACR-RADL_LNTH','RADIALE-STYLION_LNTH','HAND_LNTH','HAND_BRTH_AT_METACARPALE','FOOT_LNTH','FOOT_BRTH','THIGH_CIRC-PROXIMAL','CALF_CIRC','ARM_CIRC-AXILLARY','SITTING_HT','EYE_HT-SITTING','SPAN','INTERPUPILLARY_DIST'];
const q = (a, p) => { const i = (a.length - 1) * p, lo = Math.floor(i), hi = Math.ceil(i); return a[lo] + (a[hi] - a[lo]) * (i - lo); };
console.log('| Measure | unit | n | 5th | 50th | 95th | mean |\n|---|---|---:|---:|---:|---:|---:|');
for (const w of want) {
  const k = H.indexOf(w); if (k < 0) { console.log('| ' + w + ' | missing |'); continue; }
  const a = rows.map(r => +r[k]).filter(Number.isFinite).sort((x, y) => x - y);
  const unit = w === 'WEIGHT' ? 'kg' : 'mm', f = w === 'WEIGHT' ? 0.1 : 1;   // ANSUR weight is in 0.1 kg
  const m = a.reduce((s, x) => s + x, 0) / a.length;
  console.log(`| ${w} | ${unit} | ${a.length} | ${(q(a, .05) * f).toFixed(f < 1 ? 1 : 0)} | ${(q(a, .5) * f).toFixed(f < 1 ? 1 : 0)} | ${(q(a, .95) * f).toFixed(f < 1 ? 1 : 0)} | ${(m * f).toFixed(1)} |`);
}
