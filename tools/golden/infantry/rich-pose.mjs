// The exact composition in groundwar.js renderUnits, before host care/LAW-intent overlays.
import {adapter} from './_support/richmarine-state.mjs';
import {P} from './_support/pose-state.mjs';
import {exportGolden,plain} from './_support/common.mjs';
await exportGolden('infantry/rich-pose',()=>{
 const cases=[];
 for(const role of ['tl','ar','gren','mg','doc'])for(const stance of ['stand','crouch','prone']){
  const m=adapter.create({unit:{id:7,role,seed:3},body:{laws:1}}),R=m.r,S=R.soldier;
  Object.assign(S,{stance,stanceFrom:'stand',stanceTo:stance,stanceT:.37,speed:1.2,gait:'walk',gaitPhase:.81,yaw:.8,aimYaw:1.1,breathPhase:.62,breathDepth:.76});
  Object.assign(S.vel,{x:.7,y:0,z:-.9});S.mods={legL:.2,legR:.65,pain:.35};
  for(const mode of ['carrier','action','gl','law','no-carrier']){
   R.slot=mode==='law'?R.slots.findIndex(w=>w.key==='M72A2'):mode==='no-carrier'?99:0;
   if(R.slot===-1)continue;
   R.glMode=mode==='gl';if(R.glMode&&!R.carrier.gl)continue;
   if(R.carrier?.key==='M72A2')R.carrier.law=stance==='stand'?'closed':stance==='crouch'?'extended':'armed';
   if(R.cur)R.cur.act=mode==='action'?{name:'tactical',t:.31,dur:2.1,keys:[],data:{},ctx:{}}:null;
   const before=adapter.read(m),p=P.applyRiflemanWeaponPose(S.pose({}),R),carrier=R.carrier;
   const weapon=carrier?(carrier.key==='M16A1'&&carrier.gl?'M16A1/M203':carrier.key):null;
   cases.push({name:`${role}/${stance}/${mode}`,input:{rifleman:before.rifleman,soldier:before.soldier,slots:before.slots},output:plain({pose:p,weapon})});
  }
 }
 return cases;
});
