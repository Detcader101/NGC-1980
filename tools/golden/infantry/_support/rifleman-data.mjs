import fs from 'node:fs';import vm from 'node:vm';import {createHash}from 'node:crypto';
const source=fs.readFileSync(new URL('../../../../game/js/units/infantry/rifleman.js',import.meta.url),'utf8');
const text=source.slice(source.indexOf('export const LOADOUTS'),source.indexOf('export function createRifleman')).replace('export ','');
const d=vm.runInNewContext(text+';({LOADOUTS:Object.fromEntries(Object.entries(LOADOUTS).map(([k,v])=>[k,{...v,items:v.items()}])),HIP})',{makeItem:(fit,rounds,o={})=>({fit,...(rounds===undefined?{}:{rounds}),o})});d.source_sha256=createHash('sha256').update(source).digest('hex');
fs.writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/rifleman.data.json',import.meta.url),JSON.stringify(d,null,2)+'\n');
