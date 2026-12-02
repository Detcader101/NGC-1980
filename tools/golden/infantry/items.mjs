import * as I from '../../../game/js/units/infantry/items.js';
import {exportGolden,pure} from './_support/common.mjs';
await exportGolden('infantry/items',()=>{
  const cases=[pure('catalogue','ITEMS',[],I.ITEMS),pure('rounds','ROUNDS',[],I.ROUNDS),pure('fragments','FRAGS',[],I.FRAGS),pure('armour classes','ARMOUR_CLASS',[],I.ARMOUR_CLASS),pure('materials','MATS',[],I.MATS)];
  for(const id of Object.keys(I.ROUNDS)) for(const range of [0,25,100,300,1000]) cases.push(pure(`${id}/${range}`,'approxVelocity',[id,range],I.approxVelocity(id,range)));
  for(const [id,d] of Object.entries(I.ITEMS)) for(const tag of new Set([id,d.cat,'med','long','absent'])) cases.push(pure(`${id}/${tag}`,'hasTag',[d,tag],I.hasTag(d,tag)));
  return cases;
});
