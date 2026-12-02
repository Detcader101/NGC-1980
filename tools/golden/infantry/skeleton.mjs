import {P,poseAdapter} from './_support/pose-state.mjs';
import {exportGolden,pure,trace} from './_support/common.mjs';
await exportGolden('infantry/skeleton',()=>{
  const cases=[pure('bones','BONES',[],P.BONES),pure('fixed links','LEN',[],P.LEN),pure('hitboxes','HITBOXES',[],P.HITBOXES),pure('rest skeleton','createSkeleton',[],poseAdapter.read(P.createSkeleton()))];
  for(const o of [{},{stance:'prone',ads:1},{seat:true},{climb:.3},{swim:{ph:.4,speed:1}},{down:true}])cases.push(pure(`makePose/${JSON.stringify(o)}`,'makePose',[o],P.makePose(o)));
  const terrains=[{kind:'none'},{},{x:.35},{z:-.3},{z:.3},{step:.18},{x:.75},{step:.18,splitX:true},{kind:'nan'},{kind:'infinity'},{kind:'unreachable'}];
  for(const terrain of terrains)for(const yaw of [0,.8,-1.7]){
    const commands=Array.from({length:24},(_,n)=>{const d=n/30*1.52,x=-Math.sin(yaw)*d,z=-Math.cos(yaw)*d,y=terrain.kind==='none'||terrain.kind==='nan'||terrain.kind==='infinity'||terrain.kind==='unreachable'?0:(terrain.x||0)*x+(terrain.z||0)*z+(terrain.step&&((terrain.splitX?x:z)<-.15)?terrain.step:0);return{dt:1/30,root:{position:[x,y,z],yaw},terrain,pose:{speed:1.52,gait:'walk',gaitPhase:n/30*Math.PI*2,moveF:1.52}};});
    cases.push(trace(`terrain/${JSON.stringify(terrain)}/${yaw}`,{},commands,poseAdapter));
  }
  for(const from of ['stand','crouch','prone'])for(const to of ['stand','crouch','prone'])if(from!==to)cases.push(trace(`${from}>${to}`,{},Array.from({length:13},(_,n)=>({dt:n?1/30:0,terrain:{},root:{position:[2,8,-3],yaw:.8},pose:{stance:n===12?to:from,stanceFrom:from,stanceTo:to,stanceT:n/12,ads:.7}})),poseAdapter));
  cases.push(trace('special posture modes',{},[{},{seat:true},{climb:.3},{swim:{ph:.4,speed:1}},{down:true},{airborne:true},{}].map(pose=>({dt:.1,terrain:{x:.35},pose})),poseAdapter));
  for(const stance of ['crouch','prone'])for(const terrain of [{},{x:.35},{x:.75},{z:-.75},{z:.75},{step:.18,splitX:true},{kind:'nan'},{kind:'infinity'},{kind:'unreachable'},{x:.1,failAt:10}])cases.push(trace(`${stance}/${JSON.stringify(terrain)}`,{figure:true,weapon:'M16A1'},[{dt:0,terrain:{x:.1},pose:{stance,stanceFrom:stance,stanceTo:stance}},{dt:1/60,terrain,pose:{stance,stanceFrom:stance,stanceTo:stance}},{dt:1/60,terrain,pose:{stance,stanceFrom:stance,stanceTo:stance}}],poseAdapter));
  return cases;
});
