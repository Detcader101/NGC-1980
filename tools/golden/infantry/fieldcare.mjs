import {adapter}from './_support/fieldcare-state.mjs';import {exportGolden,trace}from './_support/common.mjs';
await exportGolden('infantry/fieldcare',()=>{const cases=[];
 for(const rich of [false,true])for(const noDoc of [false,true])for(const threat of [false,true])for(const far of [false,true]){
 const commands=[];for(let i=0;i<80;i++){if(i===15)commands.push({op:'patch',squad:{threat:null}});commands.push({dt:1});commands.push({op:'advance',dt:1});}commands.push({op:'ccp'},{op:'ccp',noSquad:true},{op:'patch',pause:true},{dt:2},{op:'patch',pause:false},{dt:2});cases.push(trace(`care/rich=${rich}/doc=${!noDoc}/threat=${threat}/far=${far}`,{seed:113,rich,noDoc,threat,far,legGone:true,world:{hidden:threat,slopeX:.1}},commands,adapter));}
 for(const moving of [false,true]){const commands=[{op:'patch',units:[[4,{moving}]]}];for(let i=0;i<45;i++){commands.push({dt:1},{op:'advance',dt:1});}commands.push({op:'patch',cas:[[2,{treated:true,toHuey:[-20,-10],conscious:true}]]},{dt:2},{op:'advance',dt:2},{dt:2});cases.push(trace(`external/moving=${moving}`,{seed:119,ext:true,far:false,legGone:true},commands,adapter));}
 for(const phase of ['go','fetch','treat','drag'])for(const rich of [false,true]){
  const jobs=[{medic:1,patient:2,state:{phase,skill:'corpsman',t:phase==='go'?91:phase==='drag'?241:2}}];
  const commands=[{dt:.1},{op:'patch',cas:[[2,{treated:phase==='drag',held:phase==='drag'?1:null,conscious:true,toHuey:phase==='drag'?[-30,20]:null}]]},{op:'jobs',jobs},{dt:1},{op:'advance',dt:1},{op:'patch',units:[[1,{alive:false}]]},{dt:1},{op:'ccp',noSquad:true}];
  cases.push(trace(`job/${phase}/rich=${rich}`,{seed:125,rich,far:true,legGone:true,world:{water:true}},commands,adapter));
 }
 for(const ext of [false,true]){const id=ext?4:2;const commands=[{op:'selfTreatment',unit:id},{dt:1},{op:'patch',units:[[id,{x:60,moving:true}]]},{dt:1},{op:'patch',units:[[id,{x:3,moving:false}]]},{dt:1},{op:'advance',dt:1},{dt:1},{op:'patch',units:[[id,{able:true}]]},{dt:1}];cases.push(trace(`treatment-takeover/ext=${ext}`,{seed:132,rich:!ext,ext},commands,adapter));}
 return cases;});
