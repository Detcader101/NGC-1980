import {adapter}from './_support/richmarine-state.mjs';
import {exportGolden,trace}from './_support/common.mjs';
await exportGolden('infantry/richmarine',()=>{
 const cases=[];
 for(const role of ['sl','tl','ar','aar','gren','mg','doc'])for(const env of [{},{slopeZ:-.25}]){
 const cmds=[{op:'state'}];for(let i=0;i<75;i++)cmds.push({dt:i%19===0?.12:1/30,ai:{move:i<30?[0,-60]:null,pace:i<30?'run':'walk',stance:i>35?'prone':'stand',...(i>60?{paceV:.75}:{})},env,steer:i<30?[0,-2.74]:[0,0],want:i>35?{fire:role==='ar'||role==='mg'?'auto':'rifle',aim:[15,.6,-75],supp:.2}:null});
 cmds.push({op:'patch',weapon:{malf:'stovepipe'}},...Array.from({length:10},()=>({dt:.5,ai:{stance:'prone'},env,steer:[0,0],want:{fire:'rifle',aim:[15,.6,-75]}})),{op:'hit',hit:{kind:'bullet',part:'armL',dmg:30,pen:40,bleed:1}},{op:'medStep',dt:.2},{op:'state'},{op:'place',at:[1,3,.7],env});
 cases.push(trace(`${role}/${JSON.stringify(env)}`,{unit:{id:7,role,seed:3},env},cmds,adapter));
 }
 for(const noSelfAid of [false,true]){const bleeds=[{id:1,region:'legL',zone:'thigh',type:'arterial',rate:500,ctl:'tq',name:'fixture',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false}];const cmds=[{op:'patch',medical:{bleeds,nextId:2}},...Array.from({length:45},(_,i)=>({op:'medStep',dt:i<30?.5:20})),{op:'state'}];cases.push(trace(`femoral/selfAid=${!noSelfAid}`,{unit:{id:10,role:'tl',seed:6},noSelfAid},cmds,adapter));}
 return cases;
});
