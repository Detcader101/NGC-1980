import './_support/view-placement-state.mjs';
import './_support/view-action-state.mjs';
import './_support/view-host-state.mjs';
import {T} from './_support/three.mjs';
import {riflemanAdapter} from './_support/state.mjs';
import {transform} from './_support/pose-state.mjs';
import {actionState,loadTransform,parts} from './_support/view-pose-state.mjs';
import {exportGolden,trace,plain,clone,mulberry32,assignState} from './_support/common.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {buildItemModel}=await import('../../../game/js/units/infantry/weaponmodels.js');
const worldCam=new T.PerspectiveCamera(75,1,.1,100);
const motionKeys=['t','kick','lag','motion','flashT','boltT','swapY','lastYaw','lastPitch','idleTime'];
const array=(map,fn)=>[...map].map(([key,v])=>[key,fn(v)]);
function uniqueBodies(vm){const h=vm.__nativeHost();return [...h.brass,...[...h.brassPool.values()].flat()];}
function effectState(x){const vm=x.vm,h=vm.__nativeHost();for(const b of uniqueBodies(vm))if(!x.brassIds.has(b)){x.brassIds.set(b,x.brassIds.size+1);}return{
 rootVisible:vm.root.visible,key:vm.key,cls:vm.cls,animation:plain(vm.animation),flash:transform(h.flash),
 models:array(h.models,M=>({group:transform(M.group),parts:parts(M)})),magazines:array(h.magazines,transform),rounds:array(h.rounds,transform),
 brass:h.brass.map(b=>({id:x.brassIds.get(b),fit:b.fit,mesh:transform(b.mesh),v:b.v.toArray(),w:b.w,t:b.t})),pool:array(h.brassPool,bs=>bs.map(b=>({id:x.brassIds.get(b),fit:b.fit,mesh:transform(b.mesh),v:b.v.toArray(),w:b.w,t:b.t}))),
 queue:h.eventQueue.map(e=>[...x.eventRegistry].find(([,v])=>v===e)[0]),seen:[...x.eventRegistry].filter(([,v])=>h.seenEvents.has(v)).map(([key])=>key)
};}
const adapter={
 create(init){const game=riflemanAdapter.create(init),rng=mulberry32(init.effectsSeed);Math.random=rng;const vm=createViewmodel(),r=game.rifleman;
  for(const slot of [0,1,2,3]){r.slot=slot;vm.update(0,r);}r.slot=0;const gl=r.carrier.gl;r.carrier.gl=null;vm.update(0,r);r.carrier.gl=gl;vm.update(0,r);
  const x={game,vm,rng,registry:new Map(),eventRegistry:new Map(),brassIds:new Map()};
  // Inspect first allocation order when the unchanged source pushes a case; reuse keeps the same id.
  vm.__nativeHost().brass.push=(...bs)=>{for(const b of bs)if(!x.brassIds.has(b))x.brassIds.set(b,x.brassIds.size+1);return Array.prototype.push.apply(vm.__nativeHost().brass,bs);};
  return x;},
 read(x){const vm=x.vm,p=vm.__nativePlacement();return{game:riflemanAdapter.read(x.game),rng:x.rng.state(),registry:[...x.registry],events:[...x.eventRegistry],motion:{...Object.fromEntries(motionKeys.filter(k=>vm[k]!==undefined).map(k=>[k,plain(vm[k])])),flashPending:p.flashPending,shots:vm.animation.shots,landings:vm.animation.landings},placement:{values:[...p.values],position:p.basePos.toArray(),quaternion:p.baseQ.toArray()},pose:actionState(x),effects:effectState(x)};},
 restore(s,init){const x=this.create(init),vm=x.vm,h=vm.__nativeHost(),a=vm.__nativeAction(),p=vm.__nativePlacement();x.game=riflemanAdapter.restore(s.game,init);x.registry=new Map(s.registry.map(([id,v])=>[id,clone(v)]));x.eventRegistry=new Map(s.events.map(([id,v])=>[id,clone(v)]));const r=x.game.rifleman;r.cur&&(r.cur.act=x.registry.get(s.pose.current)||null);
  for(const k of motionKeys)if(Object.hasOwn(s.motion,k))vm[k]=clone(s.motion[k]);else delete vm[k];p.flashPending=s.motion.flashPending;vm.animation.shots=s.motion.shots;vm.animation.landings=s.motion.landings;p.values.splice(0,p.values.length,...s.placement.values);p.basePos.fromArray(s.placement.position);p.baseQ.fromArray(s.placement.quaternion);
  const ps=s.pose;a.actionOffset.splice(0,6,...ps.offset);a.lastAction=x.registry.get(ps.last)||null;a.transition=ps.transition;vm.animation.transitions=ps.transitions;vm.animation.action=ps.action;vm.animation.progress=ps.progress;vm.state=clone(ps.state);if(ps.magOffset)vm.magOffset=clone(ps.magOffset);if(ps.barrelOffset)vm.barrelOffset=clone(ps.barrelOffset);
  // Warm construction above supplies exactly the same model/profile/item caches, without replaying history.
  const ef=s.effects;const key=ef.key.endsWith('/M203')?'M16A1':ef.key;vm.setWeapon(key,ef.key.endsWith('/M203'));vm.cls=ef.cls;vm.root.visible=ef.rootVisible;
  for(const[k,b]of ef.models){const M=h.models.get(k);loadTransform(M.group,b.group);for(const[n,t]of Object.entries(b.parts))loadTransform(n.split('/').reduce((o,k)=>o[k],M.parts),t);}
  for(const[k,t]of ef.magazines)loadTransform(h.magazines.get(k),t);for(const[k,t]of ef.rounds)loadTransform(h.rounds.get(k),t);loadTransform(h.flash,ef.flash);
  for(const[side,b]of Object.entries(ps.arms)){const arm=vm.arms[side];a.fitHand(arm.hand,b.pose.fit.gripR,b.pose.fit.trigger,b.pose.fit.thumb);for(const k of ['up','fo','hand'])loadTransform(arm[k],b[k]);arm.fromPos.fromArray(b.fromPos);arm.fromQ.fromArray(b.fromQ);arm.hand.userData.pose(b.pose.open,b.pose.index);vm.railGrip(side,b.pose.rail);}
  a.handMag.visible=ps.held.group;if(vm.handMagazine)vm.handMagazine.visible=ps.held.magazine;if(vm.handRound)vm.handRound.visible=ps.held.round;
  const bodies=new Map();for(const b of [...ef.brass,...ef.pool.flatMap(([,bs])=>bs)]){const body={mesh:buildItemModel(b.fit),fit:b.fit,v:new T.Vector3().fromArray(b.v),w:b.w,t:b.t};loadTransform(body.mesh,b.mesh);bodies.set(b.id,body);x.brassIds.set(body,b.id);}
  h.brass.splice(0,h.brass.length,...ef.brass.map(b=>bodies.get(b.id)));for(const b of h.brass)vm.root.add(b.mesh);h.brassPool.clear();for(const[k,bs]of ef.pool)h.brassPool.set(k,bs.map(b=>bodies.get(b.id)));Object.assign(vm.animation,ef.animation);
  h.eventQueue.splice(0,h.eventQueue.length,...ef.queue.map(id=>x.eventRegistry.get(id)));for(const id of ef.seen)h.seenEvents.add(x.eventRegistry.get(id));x.rng.load(s.rng);return x;},
 step(x,c){Math.random=x.rng;const r=x.game.rifleman,vm=x.vm;
  if(c.op==='reset'){vm.resetMotion();return;}if(c.op==='render'){vm.render({xr:{isPresenting:false},autoClear:true,clearDepth(){},render(){}},worldCam);return;}
  if(c.slot!==undefined){if(r.cur)r.cur.act=null;r.slot=c.slot;r.glMode=c.gl||false;}if(c.soldier)assignState(r.soldier,c.soldier);if(c.swap!==undefined)r.swap=c.swap;
  if(c.id!==undefined&&r.cur){if(c.id===null)r.cur.act=null;else{if(!x.registry.has(c.id))x.registry.set(c.id,clone(c.act));r.cur.act=x.registry.get(c.id);}}
  if(c.progress!==undefined)r.cur.act.t=c.progress*r.cur.act.dur;
  for(const[id,e]of c.events||[])if(!x.eventRegistry.has(id))x.eventRegistry.set(id,clone(e));const events=(c.refs||[]).map(id=>x.eventRegistry.get(id));
  if(c.op==='enqueue'){vm.enqueueEvents(events);return;}r.events.splice(0,r.events.length,...events);vm.update(c.dt,r);
 }
};
await exportGolden('infantry/viewhost',()=>{
 const cases=[];let event=0;
 for(const effectsSeed of [19801110,71]){
  const commands=[];const shot=(key)=>{const id=++event;return[id,{e:'wpn',weapon:key,ev:{e:'shot',w:key}}];};
  for(const[slot,gl,key]of [[0,false,'M16A1'],[0,true,'M203'],[1,false,'M60'],[2,false,'M72A2'],[3,false,'M1911A1']]){
   commands.push({dt:0,slot,gl});const e=shot(key),land=[++event,{e:'body',ev:{e:'land',v:5}}];commands.push({op:'enqueue',events:[e,land],refs:[e[0],land[0]]});
   for(let i=0;i<5;i++)commands.push({dt:i===0?.02:1/60,refs:[e[0],land[0]],soldier:{ads:i/4,camYaw:i*.03,camPitch:i*.01}});
   commands.push({op:'render'});commands.push({dt:0});commands.push({dt:.8});
  }
  commands.push({dt:0,slot:0,gl:false,id:'inspect',act:{name:'inspect',t:.4,dur:1,keys:[]}});commands.push({dt:.03,progress:.7});commands.push({dt:0,id:null});
  const many=Array.from({length:80},()=>shot('M16A1'));commands.push({op:'enqueue',events:many,refs:many.map(e=>e[0])});commands.push({dt:0});commands.push({dt:.3});commands.push({op:'reset'});
  const e=shot('M16A1');commands.push({dt:.125,events:[e],refs:[e[0]]});commands.push({dt:.5});commands.push({dt:1.2});commands.push({dt:.2,slot:99});commands.push({dt:0,slot:0});
  cases.push(trace(`effects/${effectsSeed}`,{loadout:'range',seed:1980,effectsSeed},commands,adapter));
 }
 return cases;
});
