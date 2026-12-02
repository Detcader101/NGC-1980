// Authored definitions only: no golden output is used as runtime data.
import fs from 'node:fs';
import vm from 'node:vm';
import {createHash} from 'node:crypto';
const url=new URL('../../../../game/js/units/infantry/weapons.js',import.meta.url);
const source=fs.readFileSync(url,'utf8');
const code=source.slice(source.indexOf('const clamp ='),source.indexOf('// recoil:')).replaceAll('export ','');
const data=vm.runInNewContext(code+';({FITS,BARREL_K,WEAPONS,malfOrder:Object.fromEntries(Object.entries(WEAPONS).map(([k,d])=>[k,Object.keys(d.malfMix)]))})');
data.source_sha256=createHash('sha256').update(source).digest('hex');
fs.writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/weapons.data.json',import.meta.url),JSON.stringify(data,null,2)+'\n');
