// Live authored FIG sight geometry and source ADS placement. No fixture/source edits.
import {T} from './three.mjs';
import fs from 'node:fs';
const {createRifleman}=await import('../../../../game/js/units/infantry/rifleman.js');
const {createViewmodel}=await import('../../../../game/js/units/infantry/viewmodel.js');
const rows=[];
const v=a=>new T.Vector3(...a);
function blade(part,lo,hi,ymin,xmax){
 const points=[];part.traverse(o=>{if(!o.isMesh)return;const p=o.geometry.attributes.position;for(let i=0;i<p.count;i++){const q=part.worldToLocal(o.localToWorld(v([p.getX(i),p.getY(i),p.getZ(i)])));if(Math.abs(q.x)<xmax&&q.z>lo&&q.z<hi&&q.y>ymin)points.push(q);}});
 if(!points.length)throw Error('No actual blade surface');
 const y=Math.max(...points.map(p=>p.y)),top=points.filter(p=>Math.abs(p.y-y)<1e-9);
 return part.localToWorld(v([0,y,(Math.min(...top.map(p=>p.z))+Math.max(...top.map(p=>p.z)))/2]));
}
for(const [slot,gl,key] of [[0,false,'M16A1'],[0,true,'M203'],[1,false,'M60'],[2,false,'M72A2'],[3,false,'M1911A1']]) {
 const r=createRifleman({loadout:'range',seed:1980,rng:()=>.5});r.slot=slot;r.glMode=gl;
 if(key==='M72A2')r.carrier.law='armed';
 r.soldier.ads=1;r.soldier.aimYaw=r.soldier.camYaw=0;r.soldier.aimPitch=r.soldier.camPitch=0;
 const vm=createViewmodel();
 const settings=Array.from({length:key==='M203'?15:key==='M60'?10:key==='M16A1'?2:1},(_,i)=>i);
 for(const setting of settings){
  r.cur.sight=setting;vm.update(0,r);vm.root.updateMatrixWorld(true);
  const w=vm.model,g=w.group,parts=w.parts;
  let rear,front;
  if(key==='M16A1'){rear=parts.aperture.localToWorld(v([0,.006,0]));front=g.localToWorld(v([0,0,-.5]));}
  if(key==='M203'){rear=parts.quadArm.localToWorld(v([0,.006,.006]));front=parts.quadArm.localToWorld(v([0,.012,-.066]));}
  if(key==='M60'){const slide=parts.leaf.getObjectByName('slide');rear=slide.localToWorld(v([0,.002,0]));front=parts.barrel.localToWorld(v([0,.073,-.551]));}
  if(key==='M72A2'){rear=parts.rearSight.localToWorld(v([0,.027,0]));front=parts.reticle.getWorldPosition(new T.Vector3());}
  if(key==='M1911A1'){rear=parts.slide.localToWorld(v([0,0,.003]));front=parts.slide.localToWorld(v([0,0,-.1735]));}
  const meshFront=key==='M16A1'?blade(g,-.5013,-.4987,-.014,.001):key==='M203'?blade(parts.quadArm,-.068,-.064,.009,.0016):key==='M60'?blade(parts.barrel,-.554,-.548,.06,.0013):key==='M1911A1'?blade(parts.slide,-.179,-.168,-.006,.0012):front;
  rows.push({key,setting,eyeRelief:w.sight.eyeRelief,elevation:r.cur.sightElevation(),weaponPosition:g.position.toArray(),weaponQuaternion:g.quaternion.toArray(),rear:rear.toArray(),front:front.toArray(),rearOffAxis:Math.hypot(rear.x,rear.y),frontOffAxis:Math.hypot(front.x,front.y),rearDistance:rear.length(),meshFront:meshFront.toArray()});
 }
}
fs.mkdirSync(new URL('../evidence/rs4-native-sights/',import.meta.url),{recursive:true});
fs.writeFileSync(new URL('../evidence/rs4-native-sights/source.json',import.meta.url),JSON.stringify(rows,null,2)+'\n');
console.log(JSON.stringify(rows,null,2));
