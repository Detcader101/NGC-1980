#!/usr/bin/env node
// node native/tools/addrow.mjs <findings file> <row file> <anchor: start of the row to insert after> <sentence>
// A row into the merged-domains table of docs/ngc1980/findings/native.md after a merge, and the sentence with the
// suite's count put in front of the line that begins "After ...: cargo test N passed." (kept in the repository since
// 2026-11-17: the scratchpad copy went with a reboot).
import fs from 'node:fs';
const [file, rowFile, anchor, sentence] = process.argv.slice(2);
const lines = fs.readFileSync(file, 'utf8').split('\n');
const row = fs.readFileSync(rowFile, 'utf8').trimEnd();
const at = lines.findIndex((l) => l.startsWith(anchor));
if (at < 0) throw new Error('anchor row not found');
lines.splice(at + 1, 0, row);
const s = lines.findIndex((l) => /^After .*: cargo test \d+ passed\./.test(l));
if (s < 0) throw new Error('sentence line not found');
lines[s] = sentence + ' ' + lines[s];
fs.writeFileSync(file, lines.join('\n'));
console.log('row after line', at + 1, '; sentence at line', s + 1);
