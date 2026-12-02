import './_support/oracle.mjs';
const I=await import('../../../game/js/units/infantry/inventory.js');
import {exportGolden,mulberry32,plain} from './_support/common.mjs';
await exportGolden('infantry/inventory-more',()=>{
 const out=[];
 for(const seed of [0,1,3,53,1980])for(const kind of ['rw','crate_ammo','crate_med','rw_cache'])for(const hidden of kind==='rw'?[false]:[false,true]){
  I.__goldenAllocation.set(1);const rng=mulberry32(seed);const root=kind==='rw'?I.loadoutRW(rng):I.fillCrate(kind,rng,{hidden});
  const queries={weight:I.weight(root),rounds:['556','762n','45','rw'].map(cal=>I.countRounds(root,cal)),containers:I.containers(root).map(o=>o.uid),armour:I.armour(root).map(o=>o.uid)};
  out.push({name:`${kind}/${seed}/${hidden}`,input:{kind,seed,hidden},output:plain({root,allocation:I.__goldenAllocation.get(),rng:rng.state(),queries})});
 }
 return out;
});
