import {riflemanAdapter} from './_support/state.mjs';
import {exportGolden,trace} from './_support/common.mjs';
await exportGolden('infantry/rifleman',()=>{
  const cases=[];
  for(const loadout of ['rifleman','grenadier','gunner','range']) {
    const commands=Array.from({length:100},(_,n)=>({dt:1/30,input:{move:n<25?[0,1]:[0,0],ads:n>25,fire:n>40&&n<65&&n%3===0,stance:n===20?'crouch':n===30?'prone':null,actions:n===66?['reload']:n===75?['slot2']:n===95?['inspect']:[]},env:{slopeX:.15}}));
    cases.push(trace(loadout,{loadout,seed:1980},commands,riflemanAdapter));
  }
  for(const hit of [{z:-4,material:'wood',thickness:25},{z:-4,material:'steel',thickness:20},{z:-4,body:true,part:'thorax'},{z:-4,body:true,part:'head',armour:[{material:'helmet',thickness:1.2}]}]){
    cases.push(trace(`hit/${JSON.stringify(hit)}`,{loadout:'rifleman',seed:1980},Array.from({length:24},(_,n)=>({dt:1/30,input:{ads:true,fire:n===18},env:{hit}})),riflemanAdapter));
  }
  return cases;
});
