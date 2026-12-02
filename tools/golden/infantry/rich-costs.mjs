// Whole real RichMarine calls, with source-prepared fixed states for reproducible costs and exact optimization proof.
import assert from 'node:assert/strict';
import {adapter} from './_support/richmarine-state.mjs';
import {exportGolden,trace,plain} from './_support/common.mjs';
const stand={dt:1/30,ai:{move:null,pace:'walk',stance:'stand'},env:{},steer:[0,0],want:null};
const walk={...stand,ai:{move:[0,-60],pace:'walk',stance:'stand'},steer:[0,-1.52]};
const fire={...stand,ai:{move:null,pace:'walk',stance:'prone'},want:{fire:'auto',aim:[30,.6,-90],supp:0,burstS:.35,pause:1.2,gap:1}};
function prepare(init){
 const m=adapter.create(init),name=init.scenario;
 for(let i=0;i<60;i++)adapter.step(m,name==='walk'?walk:stand);
 if(name==='wounded'){
  adapter.step(m,{op:'hit',hit:{kind:'bullet',part:'armL',dmg:30,pen:40,bleed:1}});
  adapter.step(m,{op:'medStep',dt:.1});
 }
 if(name==='treatment'){
  adapter.step(m,{op:'patch',medical:{bleeds:[{id:900,region:'legL',zone:'thigh',type:'arterial',rate:500,ctl:'tq',name:'fixture',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false}],nextId:901}});
  adapter.step(m,{op:'medStep',dt:.1});assert(m.rm.M.action,'real source treatment required');
 }
 if(name==='fire'){
  let ready=null;
  for(let i=0;i<1800;i++){
   const state=plain(adapter.read(m));adapter.step(m,fire);
   if(m.last.length){ready=state;break;}
  }
  assert(ready,'real accepted source shot required');
  const out=adapter.restore(ready,init);
  if(init.medicalTick)adapter.step(out,{op:'patch',rm:{medAcc:.075}});
  return out;
 }
 if(init.medicalTick)adapter.step(m,{op:'patch',rm:{medAcc:.075}});
 return m;
}
await exportGolden('infantry/rich-costs',()=>{
 const cases=[];
 for(const scenario of ['stand','walk','fire','wounded','treatment'])for(const medicalTick of [false,true]){
  const init={unit:{id:7,role:'ar',seed:3},env:{},scenario,medicalTick,noSelfAid:scenario==='wounded'};
  const command=scenario==='walk'?walk:scenario==='fire'?fire:stand;
  const c=trace(`${scenario}/${medicalTick?'medical-tick':'ordinary'}`,init,[command],{...adapter,create:prepare});
  if(scenario==='fire')assert.equal(c.steps[0].next.last.length,1);
  if(scenario==='walk')assert(c.steps[0].state.soldier.speed>1.5);
  if(scenario==='treatment')assert.equal(c.steps[0].state.medical.action.kind,'tq');
  if(medicalTick)assert.equal(c.steps[0].next.rm.medAcc,0);
  cases.push(c);
 }
 return cases;
});
