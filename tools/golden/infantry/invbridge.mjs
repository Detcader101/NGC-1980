import {adapter}from './_support/invbridge-state.mjs';
import {exportGolden,trace}from './_support/common.mjs';
await exportGolden('infantry/invbridge',()=>{
 const cases=[];
 for(const kit of ['rifleman','grenadier','mg','corpsman']){
  const cmds=[{op:'view',item:'mag_m16_20',rounds:[0,3,0,18]},{op:'find',fit:'M16-20',prefer:'fullest'},{op:'find',fit:'M16-20',prefer:'emptiest'}];
  for(let i=0;i<90;i++)cmds.push({dt:.1,input:{ads:true,fire:i<25&&i%2===0,actions:i===30?['reload']:i===65?['slot2']:[]},env:{}});
  cmds.push({op:'resupply'},{op:'gearMag'},{op:'drop',slot:'holster'},{op:'add',slot:'holster',item:'m1911a1'},{dt:.1,input:{},env:{}});
  cases.push(trace(kit,{kit,seed:1987},cmds,adapter));
 }return cases;
});
