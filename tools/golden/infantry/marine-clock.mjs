// groundsim's rich-to-cheap stance copy, including marine.js's undefined duration defect.
import assert from 'node:assert/strict';
import {createMarine,partAt} from '../../../game/js/units/groundwar/marine.js';
import {exportGolden,plain,nanAsNull,assignState} from './_support/common.mjs';
const env={height:(x,z)=>.3*x-.2*z};
const mark=b=>{
 const s={...b};
 // Only these named fields may be NaN. Everything else still goes through plain's finite guard.
 for(const k of ['stanceT','stanceDur'])if(Number.isNaN(s[k]))s[k]=nanAsNull([s[k]])[0];
 return plain(s);
};
function restore(s){const b=createMarine();assignState(b,s);for(const k of ['stanceT','stanceDur'])if(s[k]===null)b[k]=NaN;return b;}
function read(b){return {body:mark(b),clock:nanAsNull([b.stanceT,b.stanceDur===undefined?NaN:b.stanceDur]),height:b.height(),part:partAt(b,{x:b.x+.23,y:b.y+.9,z:b.z}),segments:[b.segHit(-4,.22,0,4,.22,0,.02),b.segHit(-4,1,0,4,1,0,.02)]};}
await exportGolden('infantry/marine-clock',()=>{
 const cases=[];
 for(const from of ['stand','crouch','prone'])for(const to of ['stand','crouch','prone'])
 for(const clock of [0,.25,.75,1,'nan'])for(const duration of ['undefined','nan',.8]){
  const b=createMarine({role:'tl',seed:13,env});
  Object.assign(b,{stance:from,stanceFrom:from,stanceTo:to,stanceT:clock==='nan'?NaN:clock});
  if(duration!=='undefined')b.stanceDur=duration==='nan'?NaN:duration;
  const steps=[];
  for(const [i,dt] of [0,1/60,.5].entries()){
   const command={stance:i===2?'prone':to,vx:1,vz:-2,face:.7};
   const state=read(b);b.step(dt,command,env);const next=read(b);
   const r=restore(state.body);assert.deepEqual(read(r),state);r.step(dt,command,env);assert.deepEqual(read(r),next);
   steps.push({state,input:{dt,command},next});
  }
  cases.push({name:`${from}>${to}/clock=${clock}/duration=${duration}`,input:{from,to,clock,duration},steps,output:read(b)});
 }
 return cases;
});
