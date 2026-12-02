// Authored source declarations only; never reads golden answers.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import * as I from '../../../../game/js/units/infantry/items.js';
const source=new URL('../../../../game/js/units/infantry/items.js',import.meta.url);
const data={};for(const k of ['S','ROUNDS','FRAGS','ARMOUR_CLASS','MATS','ITEMS','ERA_LABEL'])data[k]=I[k];
writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/items.data.json',import.meta.url),JSON.stringify(data,null,2)+'\n');
writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/items.source.json',import.meta.url),JSON.stringify({source:'game/js/units/infantry/items.js',sha256:createHash('sha256').update(readFileSync(source)).digest('hex')},null,2)+'\n');
const inv=readFileSync(new URL('../../../../game/js/units/infantry/inventory.js',import.meta.url),'utf8');
const loot=Function('return ('+inv.match(/const LOOT = (\{[\s\S]*?\n\});/)[1]+')')();
writeFileSync(new URL('../../../../native/crates/ngc-infantry/src/inventory.data.json',import.meta.url),JSON.stringify({source_sha256:createHash('sha256').update(inv).digest('hex'),item_order:Object.keys(I.ITEMS),slot_order:Object.fromEntries(Object.entries(I.ITEMS).filter(([,d])=>d.slots).map(([k,d])=>[k,Object.keys(d.slots)])),loot},null,2)+'\n');
