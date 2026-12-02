#!/usr/bin/env node
// Every fixed simulation frame of all six transitions, three loads and two world support heights.
import fs from 'node:fs';
import {gzipSync} from 'node:zlib';
import {register} from 'node:module';
import {createSoldier} from '../game/js/units/infantry/soldier.js';
import {createContactProbe} from './infantrymeasure.mjs';
register('data:text/javascript,'+encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js',import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
const T=await import('three');
const {buildMarine,makePose,poseSkeleton,BONES,LEN}=await import('../game/js/units/infantry/soldiermodel.js');
let passed=0,failed=0;const rows=[],traces=[],HZ=240;
const check=(name,ok,data)=>{console.log(`${ok?'PASS':'FAIL'} ${name}: ${JSON.stringify(data)}`);ok?passed++:failed++;};
for(const load of [0,20,40])for(const floor of [0,8])for(const ads of [0,1])for(const from of ['stand','crouch','prone'])for(const to of ['stand','crouch','prone']){
  if(from===to)continue;
  const sk=buildMarine({weapon:'M16A1',detail:'low'}),S=createSoldier({load,rng:()=>.5,swayScale:0});S.place(2,floor,-3,.8,from);S.ads=ads;
  sk.root.position.set(2,floor,-3);sk.root.rotation.y=.8;
  const read=createContactProbe(T,sk,BONES.map(b=>b[0])),height=()=>floor;
  let minGap=Infinity,minBone=Infinity,minSole=Infinity,minHand=Infinity,minWeapon=Infinity,handsInTorso=0,weaponInTorso=0,limbError=0,maxStep=0,previous=null,frames=0,supportFrames=0;
  const byBone={},a=new T.Vector3(),b=new T.Vector3();
  for(let n=0;n<1200;n++){
    if(n)S.step(1/HZ,n===1?{stance:to,ads:!!ads}:{ads:!!ads},{groundY:height});
    poseSkeleton(sk,makePose(S.pose()),n?1/HZ:0,height);
    const r=read(height),points=Object.fromEntries(Object.entries(sk.bones).map(([k,v])=>[k,v.getWorldPosition(new T.Vector3())]));
    for(const [k,v] of Object.entries(r.byBone))byBone[k]=Math.min(byBone[k]??Infinity,v);
    if(previous)for(const k of Object.keys(points))maxStep=Math.max(maxStep,points[k].distanceTo(previous[k]));previous=points;
    for(const side of ['L','R'])for(const [x,y,l] of [['thigh','shin',LEN.thigh],['shin','foot',LEN.shin],['upperArm','forearm',LEN.upperArm],['forearm','hand',LEN.forearm]]){
      sk.bones[x+side].getWorldPosition(a);sk.bones[y+side].getWorldPosition(b);limbError=Math.max(limbError,Math.abs(a.distanceTo(b)-l));
    }
    minGap=Math.min(minGap,r.minGap);minBone=Math.min(minBone,r.minBone);minSole=Math.min(minSole,r.minSole);minHand=Math.min(minHand,r.minHand);minWeapon=Math.min(minWeapon,r.minWeapon);
    handsInTorso+=r.handsInTorso;weaponInTorso+=r.weaponInTorso;frames++;
    const support=sk.state.stanceSupport;if(support?.weight>.9&&support.ground>.95&&r.minHand<.02)supportFrames++;
    if(process.env.INFANTRY_TRACE)traces.push({load,floor,ads,from,to,frame:n,t:S.stanceT,support: support?{...support}:null,...r});
    if(n>1&&S.stanceT===1&&S.stance===to)break;
  }
  const row={load,floor,ads,from,to,hz:HZ,frames,duration:S.stanceDur,minGap,minBone,minSole,minHand,minWeapon,handsInTorso,weaponInTorso,limbError,maxStep,byBone,supportFrames};rows.push(row);
  const name=`${from}>${to}, ${load} kg, floor ${floor}, ADS ${ads}`;
  check(name+' floor clearance',minGap>=-.02&&Number.isFinite(minGap),{minBone,minSole,minHand,minWeapon});
  check(name+' hands and rifle outside torso',handsInTorso===0&&weaponInTorso===0,{handsInTorso,weaponInTorso});
  check(name+' continuous fixed-length rig and endpoint',limbError<1e-6&&maxStep<.04&&S.stance===to&&S.stanceT===1,{limbError,maxStep,frames});
  if(from==='prone'||to==='prone')check(name+' supporting palm reaches the surface',supportFrames>0,{supportFrames,minHand});
}
if(process.env.INFANTRY_TRACE){const file=process.env.INFANTRY_TRACE,data=JSON.stringify({passed,failed,rows,traces})+'\n';fs.writeFileSync(file,file.endsWith('.gz')?gzipSync(data):data);fs.writeFileSync(file.replace(/\.json(?:\.gz)?$/,'.summary.json'),JSON.stringify({passed,failed,rows},null,2)+'\n');}
console.log(`${passed} passed, ${failed} failed`);process.exitCode=failed?1:0;
