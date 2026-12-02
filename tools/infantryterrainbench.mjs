#!/usr/bin/env node
// Per-foot production skeleton contracts. Traces retain the actual sole and ground heights.
import fs from 'node:fs';
import {register} from 'node:module';
import {createTerrainProbe} from './infantryterrainmeasure.mjs';
import {createContactProbe} from './infantrymeasure.mjs';
import {createSoldier} from '../game/js/units/infantry/soldier.js';
register('data:text/javascript,'+encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js',import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
const T=await import('three');
const {createSkeleton,buildMarine,makePose,poseSkeleton,LEN,BONES}=await import('../game/js/units/infantry/soldiermodel.js');
const point=new T.Vector3(), hip=new T.Vector3(), knee=new T.Vector3(), ankle=new T.Vector3();
let passed=0,failed=0;const traces=[];
const check=(name,ok,data)=>{console.log(`${ok?'PASS':'FAIL'} ${name}: ${JSON.stringify(data)}`);ok?passed++:failed++;};
for(const [name,height] of [['cross-slope',(x,z)=>x*.35],['uphill',(x,z)=>-z*.3],['downhill',(x,z)=>z*.3],['step',(x,z)=>z<-.15?.18:0]])for(const yaw of [0,.8,-1.7]) {
  const ground=name==='step'?(x,z)=>(-Math.sin(yaw)*x-Math.cos(yaw)*z)>.15?.18:0:height;
  const sk=createSkeleton();sk.root.rotation.y=yaw;
  let minGap=Infinity,limbError=0,targetError=0,finite=true,fitCount=0,maxSlide=0;
  const last=[null,null];
  for(let n=0;n<480;n++){
    const distance=n/240*1.52,phase=n/240*2*Math.PI;
    sk.root.position.set(-Math.sin(yaw)*distance,0,-Math.cos(yaw)*distance);
    sk.root.position.y=ground(sk.root.position.x,sk.root.position.z);
    poseSkeleton(sk,makePose({speed:1.52,gait:'walk',gaitPhase:phase,moveF:1.52}),1/240,ground);
    sk.root.updateMatrixWorld(true);
    for(let i=0;i<2;i++){
      const side=i?'R':'L',c=sk.state.footContacts[i];
      const foot=sk.bones['foot'+side];foot.getWorldPosition(ankle);sk.bones['thigh'+side].getWorldPosition(hip);sk.bones['shin'+side].getWorldPosition(knee);
      limbError=Math.max(limbError,Math.abs(hip.distanceTo(knee)-LEN.thigh),Math.abs(knee.distanceTo(ankle)-LEN.shin));
      if(c.fitted){fitCount++;targetError=Math.max(targetError,Math.hypot(ankle.x-c.x,ankle.y-c.y,ankle.z-c.z));}
      let soleGap=Infinity;for(const x of [-.054,.054])for(const z of [-.189,.069]){point.set(x,-.071,z);foot.localToWorld(point);soleGap=Math.min(soleGap,point.y-ground(point.x,point.z));minGap=Math.min(minGap,soleGap);}
      if(c.support&&last[i]&&name!=='step')maxSlide=Math.max(maxSlide,ankle.distanceTo(last[i]));
      last[i]=c.support?ankle.clone():null;
      finite&&=foot.matrixWorld.elements.every(Number.isFinite);
      if(n%12===0)traces.push({fixture:name,yaw,frame:n,side,minSoleGap:soleGap,active:c.active,support:c.support,fitted:c.fitted,ankle:[ankle.x,ankle.y,ankle.z],target:[c.x,c.y,c.z],ground:ground(ankle.x,ankle.z)});
    }
  }
  check(`${name} yaw ${yaw}: finite and fixed limb lengths`,finite&&limbError<1e-6,{limbError});
  check(`${name} yaw ${yaw}: terrain target reached and sole clears`,fitCount>0&&targetError<1e-6&&minGap>-.002&&maxSlide<.001,{fitCount,targetError,minGap,maxSlide});
}
// Flat callbacks must preserve every existing bone transform exactly; invalid floors never poison bones.
for(const ground of [()=>0,()=>Infinity,()=>NaN,()=>100]){
  const a=createSkeleton(),b=createSkeleton();let error=0;
  for(let n=0;n<80;n++){
    const p=makePose({speed:2.74,gait:'run',gaitPhase:n*.1,moveR:2.74});poseSkeleton(a,p,1/60);poseSkeleton(b,p,1/60,ground);
    for(const k of Object.keys(a.bones)){const x=a.bones[k].matrixWorld.elements,y=b.bones[k].matrixWorld.elements;for(let j=0;j<16;j++)error=Math.max(error,Math.abs(x[j]-y[j]));}
  }
  check('flat/invalid/unreachable floor preserves fallback',error===0,{height:ground(),error});
}
for(const extra of [{seat:true},{climb:.3},{swim:{ph:.4,speed:1}},{down:true},{airborne:true}]){
  const sk=createSkeleton();poseSkeleton(sk,makePose({}),0,()=>.1);let calls=0;poseSkeleton(sk,makePose(extra),0,()=>{calls++;return .1;});check('special pose bypasses terrain sampling',calls===0&&sk.state.footContacts.every(c=>!c.active),{extra,calls});
}
const lowRows=[];
for(const stance of ['crouch','prone']){
  for(const invalid of [()=>0,()=>Infinity,()=>NaN,()=>100]){
    const a=buildMarine({weapon:'M16A1',detail:'low'}),b=buildMarine({weapon:'M16A1',detail:'low'});let error=0;
    for(let n=0;n<12;n++){const p=makePose({stance,stanceFrom:stance,stanceTo:stance,gaitPhase:n*.3});poseSkeleton(a,p,1/60);poseSkeleton(b,p,1/60,invalid);for(const k of Object.keys(a.bones))for(let j=0;j<16;j++)error=Math.max(error,Math.abs(a.bones[k].matrixWorld.elements[j]-b.bones[k].matrixWorld.elements[j]));for(let j=0;j<16;j++)error=Math.max(error,Math.abs(a.weaponModel.group.matrixWorld.elements[j]-b.weaponModel.group.matrixWorld.elements[j]));}
    check(stance+' flat/invalid/unreachable sampler is bit-exact fallback',error===0,{height:invalid(),error});
  }
  for(const failAt of [2,10,30,70,120]){
    const a=buildMarine({weapon:'M16A1',detail:'low'}),b=buildMarine({weapon:'M16A1',detail:'low'}),p=makePose({stance,stanceFrom:stance,stanceTo:stance});
    poseSkeleton(a,p,0,()=>.1);poseSkeleton(b,p,0,()=>.1);let calls=0,error=0;poseSkeleton(a,p,1/60);poseSkeleton(b,p,1/60,()=>++calls>=failAt?NaN:.1);
    for(const k of Object.keys(a.bones))for(let j=0;j<16;j++)error=Math.max(error,Math.abs(a.bones[k].matrixWorld.elements[j]-b.bones[k].matrixWorld.elements[j]));for(let j=0;j<16;j++)error=Math.max(error,Math.abs(a.weaponModel.group.matrixWorld.elements[j]-b.weaponModel.group.matrixWorld.elements[j]));
    check(stance+' late invalid sample rolls back exactly after valid terrain history',error===0&&a.person.gripProfiles.L===b.person.gripProfiles.L,{failAt,calls,error});
  }
  for(const [name,height,rootZ] of [['cross-35',(x,z)=>x*.35,0],['cross-75',(x,z)=>x*.75,0],['uphill-75',(x,z)=>-z*.75,0],['downhill-75',(x,z)=>z*.75,0],['split-step',(x,z)=>x>0?.18:0,0],['forward-step',(x,z)=>z<-.15?.18:0,-.5]])for(const yaw of [0,.8,-1.7]){
    const sk=buildMarine({weapon:'M16A1',detail:'low'}),z=name==='forward-step'&&stance==='crouch'?0:rootZ;sk.root.position.set(0,height(0,z),z);sk.root.rotation.y=yaw;
    let queries=0;poseSkeleton(sk,makePose({stance,stanceFrom:stance,stanceTo:stance}),0,(x,z)=>{queries++;return height(x,z);});
    const r=createTerrainProbe(T,sk)(height,stance),full=createContactProbe(T,sk,BONES.map(b=>b[0]))(height);let limbError=0;
    for(const side of ['L','R'])for(const [a,b,l] of [['thigh','shin',LEN.thigh],['shin','foot',LEN.shin],['upperArm','forearm',LEN.upperArm],['forearm','hand',LEN.forearm]]){sk.bones[a+side].getWorldPosition(hip);sk.bones[b+side].getWorldPosition(knee);limbError=Math.max(limbError,Math.abs(hip.distanceTo(knee)-l));}
    lowRows.push({fixture:name,yaw,stance,...r,limbError,queries,full});
    check(`${stance} ${name} yaw ${yaw}: supports clear surface`,r.finite&&r.minGap>=-.002,{parts:r.parts,minGap:r.minGap});
    check(`${stance} ${name} yaw ${yaw}: bounded contact fit and fixed links`,r.fit?.active&&r.fit.maxCorrection<=.320001&&limbError<1e-6,{fit:r.fit,limbError});
    check(`${stance} ${name} yaw ${yaw}: hands and weapon preserve clearance`,full.minGap>=-.02&&!full.handsInTorso&&!full.weaponInTorso,{minGap:full.minGap,handsInTorso:full.handsInTorso,weaponInTorso:full.weaponInTorso});
  }
}
for(const stance of ['crouch','prone'])for(const load of [0,40])for(const [fixture,height] of [['slope',(x,z)=>x*.35],['bound',(x,z)=>x*.75],['step',(x,z)=>x>0?.18:0]]){
  const sk=buildMarine({weapon:'M16A1',detail:'low'}),S=createSoldier({load,rng:()=>.5,swayScale:0});S.place(0,height(0,0),0,0,stance);
  const read=createTerrainProbe(T,sk),full=createContactProbe(T,sk,BONES.map(b=>b[0]));let gap=Infinity,weaponGap=Infinity,overlap=0,maxCorrection=0,active=0;
  for(let n=0;n<240;n++){
    S.step(1/120,{move:[0,1],walk:true},{groundY:height});sk.root.position.set(S.pos.x,S.pos.y,S.pos.z);sk.root.rotation.y=S.yaw;poseSkeleton(sk,makePose(S.pose()),1/120,height);
    if(n%10===0){const r=read(height),w=full(height);gap=Math.min(gap,r.minGap);weaponGap=Math.min(weaponGap,w.minGap);overlap+=w.handsInTorso+w.weaponInTorso;maxCorrection=Math.max(maxCorrection,r.fit?.maxCorrection||0);active+=!!r.fit?.active;}
  }
  check(`${stance} ${fixture} moving under ${load} kg: contact clearance`,gap>=-.002,{gap});
  check(`${stance} ${fixture} moving under ${load} kg: bounded active fit`,active===24&&maxCorrection<=.320001,{active,maxCorrection});
  check(`${stance} ${fixture} moving under ${load} kg: hands and rifle`,weaponGap>=-.02&&overlap===0,{weaponGap,overlap});
}
if(process.env.INFANTRY_TRACE){fs.writeFileSync(process.env.INFANTRY_TRACE,JSON.stringify({passed,failed,traces,lowRows},null,2)+'\n');}
console.log(`${passed} passed, ${failed} failed`);process.exitCode=failed?1:0;
