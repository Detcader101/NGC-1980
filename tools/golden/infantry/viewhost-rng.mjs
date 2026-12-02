import './_support/view-host-state.mjs';
import './_support/three.mjs';
import {exportGolden,pure,mulberry32} from './_support/common.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {createRifleman}=await import('../../../game/js/units/infantry/rifleman.js');
await exportGolden('infantry/viewhost-rng',()=>{
 const rng=mulberry32(19801110),previous=Math.random;let calls=0,vm,R;const cases=[];
 Math.random=()=>{calls++;return rng();};
 const commands=[];
 for(let j=0;j<3;j++){
  commands.push({op:'new'});
  for(const[key,gl]of [['M16A1',true],['M60',false],['M72A2',false],['M1911A1',false],['M16A1',false],['M16A1',true]])commands.push({op:'set',key,gl});
  for(const[slot,gl]of [[0,false],[0,true],[1,false],[2,false],[3,false],[0,false],[1,false],[3,false]])commands.push({op:'update',slot,gl});
  commands.push({op:'shot',slot:0,count:30});commands.push({op:'reset'});commands.push({op:'shot',slot:0,count:12});commands.push({op:'update',slot:1,gl:false});commands.push({op:'shot',slot:1,count:2});commands.push({op:'reset'});commands.push({op:'shot',slot:3,count:3});commands.push({op:'reset'});
 }
 try{for(const command of commands){const before=calls;
  if(command.op==='new'){R=createRifleman({loadout:'range',seed:1980});vm=createViewmodel();}
  else if(command.op==='set')vm.setWeapon(command.key,command.gl);
  else if(command.op==='reset')vm.resetMotion();
  else{R.slot=command.slot;R.glMode=command.gl||false;if(command.op==='shot'){const key=R.cur.key;vm.enqueueEvents(Array.from({length:command.count},()=>({e:'wpn',weapon:key,ev:{e:'shot',w:key}})));}R.events.length=0;vm.update(0,R);}
  const h=vm.__nativeHost();cases.push(pure(`alloc/${cases.length}`,'operation',[command],{draws:calls-before,cursor:rng.state(),key:vm.key,models:[...h.models.keys()],magazines:[...h.magazines.keys()],rounds:[...h.rounds.keys()],profiles:['L','R'].map(sd=>[...vm.arms[sd].hand.userData.profiles.keys()]),brass:vm.animation.brass,brassAllocated:vm.animation.brassAllocated}));
 }}finally{Math.random=previous;}
 return cases;
});
