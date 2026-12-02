import fs from 'node:fs';import vm from 'node:vm';import {createHash}from 'node:crypto';
const source=fs.readFileSync(new URL('../../../../game/js/units/infantry/soldier.js',import.meta.url),'utf8');
const helpers=source.slice(source.indexOf('const clamp ='),source.indexOf('// ------------------------------------------------------------------------------------------------ physiology')).replaceAll('export ','');
const initial=source.slice(source.indexOf('  const S = {'),source.indexOf('  const ev ='));
const data=vm.runInNewContext(helpers+';const o={};'+initial+';({BODY,SPEED,STANCE_T,ETA,SWAY_MOA,RECOIL_STANCE,defaults:Object.fromEntries(Object.entries(Object.getOwnPropertyDescriptors(S)).filter(([k,d])=>!d.get).map(([k,d])=>[k,d.value]))})');
data.source_sha256=createHash('sha256').update(source).digest('hex');
fs.writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/soldier.data.json',import.meta.url),JSON.stringify(data,null,2)+'\n');
