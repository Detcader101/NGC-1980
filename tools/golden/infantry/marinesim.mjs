import {adapter} from './_support/marine-sim-state.mjs';
import {exportGolden,pure,trace} from './_support/common.mjs';
const {STEP,SURF_MAP}=await import('../../../game/js/marinesim.js');
await exportGolden('infantry/marinesim',()=>{
 const cases=[pure('STEP','STEP',[],STEP),pure('surface map','SURF_MAP',[],SURF_MAP)];
 for(const[key,place,base]of[['rifleman',[-60,0,20,-Math.PI/2],{move:[0,1],walk:true}],['grenadier',[0,0,20,0],{ads:true}],['mg',[0,0,20,0],{bipod:true}],['deck',[203,8,10,0],{}],['ladder',[200,-1.3,30.7,0],{move:[0,1],ads:true,fire:true}],['water',[110,-1.3,30,0],{move:[0,1],ads:true,fire:true,dive:true}]]){
  let time=0;const commands=Array.from({length:48},(_,i)=>{const dt=[0,1/120,1/60,1/30,.11,.4][i%6];time+=dt;return{dt,input:{move:[0,0],look:[.01,-.003],actions:[],...base,...(i===1?{jump:true}:{}),...(i===3?{stance:'crouch'}:{}),...(i===8?{actions:['reload']}:{}),...(i>30?{fire:i%3===0,ads:true}:{}),...(i===39?{stance:'prone'}:{})},...(key==='deck'?{ship:{p:{x:200+time*2,y:time*.1,z:0},yaw:time*.02,att:{heave:.1*Math.sin(time),pitch:.01*Math.sin(time*.3),roll:.02*Math.cos(time*.3)}}}:{})};});
  commands.push({op:'afterWar',ship:{p:{x:214,y:1,z:-1},yaw:.12,att:{heave:.1,pitch:.01,roll:-.01}}},{op:'walkerPlace',at:[10,0,20,0]},{op:'place',at:[0,0,20,1.2,'prone']},{op:'patch',ms:{burden:{v:.7,drain:3.5}}},{dt:.25,input:{move:[1,1],sprint:true,fire:true}},{op:'hit',hit:{round:'M193',velocity:900,part:'legL',zone:'thigh',dir:[0,0,1],kind:'bullet',source:'TEST'}},{dt:.11,input:{move:[0,1],sprint:true}},{op:'resupply'},{op:'reset'},{dt:.125,input:{}},{op:'afterWar'});
  cases.push(trace(key,{seed:17,loadout:['grenadier','mg'].includes(key)?key:'rifleman',swayScale:.3,place},commands,adapter));
 }
 return cases;
});
