import './_support/view-placement-state.mjs';
import './_support/view-action-state.mjs';
import {T} from './_support/three.mjs';
import {riflemanAdapter} from './_support/state.mjs';
import {transform} from './_support/pose-state.mjs';
import {exportGolden,trace,plain,clone,assignState} from './_support/common.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const motionKeys=['t','kick','lag','motion','flashT','boltT','swapY','lastYaw','lastPitch','idleTime'];
function actionPlain(a){if(!a)return null;const out=plain(a,['ctx']);if(a.ctx)out.ctx=plain(a.ctx,['inv']);return out;}
function parts(M){const out={};const visit=(v,path)=>{if(v?.isObject3D){out[path]=transform(v);return;}if(v&&typeof v==='object'&&!v.isVector3&&!v.isQuaternion)for(const[k,x]of Object.entries(v))visit(x,path?path+'/'+k:k);};visit(M.parts,'');return out;}
function loadTransform(b,s){b.position.fromArray(s.position);b.scale.fromArray(s.scale);b.visible=s.visible;[b.rotation._x,b.rotation._y,b.rotation._z,b.rotation._order]=s.rotation;[b.quaternion._x,b.quaternion._y,b.quaternion._z,b.quaternion._w]=s.quaternion;}
function actionState(x){const vm=x.vm,p=vm.__nativeAction(),id=a=>a?[...x.registry].find(([,v])=>v===a)?.[0]??null:null;return{
 offset:[...p.actionOffset],last:id(p.lastAction),current:id(x.game.rifleman.cur.act),transition:p.transition,transitions:vm.animation.transitions,action:vm.animation.action,progress:vm.animation.progress,state:plain(vm.state),
 magOffset:vm.magOffset??null,barrelOffset:vm.barrelOffset??null,
 held:{group:p.handMag.visible,magazine:vm.handMagazine?.visible??false,round:vm.handRound?.visible??false},
 arms:Object.fromEntries(Object.entries(vm.arms).map(([sd,a])=>[sd,{up:transform(a.up),fo:transform(a.fo),hand:transform(a.hand),fromPos:a.fromPos.toArray(),fromQ:a.fromQ.toArray(),pose:{fit:{gripR:a.hand.userData.gripR,trigger:a.hand.userData.trigger,thumb:a.hand.userData.thumb},open:a.hand.userData.open,index:a.hand.userData.index,rail:a.hand.userData.railAmount,wrist:a.hand.userData.wrist.toArray(),weights:[...a.hand.userData.shapes.grip.morphTargetInfluences]}}])),weapon:{group:transform(vm.model.group),parts:parts(vm.model)}
};}
const adapter={
 create(init){const game=riflemanAdapter.create(init);game.rifleman.slot=init.slot;game.rifleman.glMode=init.gl;if(init.bare)game.rifleman.carrier.gl=null;const vm=createViewmodel();vm.update(0,game.rifleman);return{game,vm,registry:new Map()};},
 read(x){const vm=x.vm,p=vm.__nativePlacement();return{game:riflemanAdapter.read(x.game),registry:[...x.registry].map(([id,a])=>[id,actionPlain(a)]),motion:{...Object.fromEntries(motionKeys.filter(k=>vm[k]!==undefined).map(k=>[k,plain(vm[k])])),flashPending:p.flashPending,shots:vm.animation.shots,landings:vm.animation.landings},placement:{values:[...p.values],position:p.basePos.toArray(),quaternion:p.baseQ.toArray()},pose:actionState(x)};},
 restore(v,init){const x=this.create(init);x.game=riflemanAdapter.restore(v.game,init);x.registry=new Map(v.registry.map(([id,a])=>[id,clone(a)]));const r=x.game.rifleman,vm=x.vm,p=vm.__nativePlacement(),a=vm.__nativeAction(),s=v.pose;r.cur.act=x.registry.get(s.current)||null;
  for(const k of motionKeys)if(Object.hasOwn(v.motion,k))vm[k]=clone(v.motion[k]);else delete vm[k];p.flashPending=v.motion.flashPending;vm.animation.shots=v.motion.shots;vm.animation.landings=v.motion.landings;p.values.splice(0,p.values.length,...v.placement.values);p.basePos.fromArray(v.placement.position);p.baseQ.fromArray(v.placement.quaternion);
  a.actionOffset.splice(0,6,...s.offset);a.lastAction=x.registry.get(s.last)||null;a.transition=s.transition;vm.animation.transitions=s.transitions;vm.animation.action=s.action;vm.animation.progress=s.progress;vm.state=clone(s.state);if(s.magOffset)vm.magOffset=clone(s.magOffset);if(s.barrelOffset)vm.barrelOffset=clone(s.barrelOffset);a.handMag.visible=s.held.group;if(vm.handMagazine)vm.handMagazine.visible=s.held.magazine;if(vm.handRound)vm.handRound.visible=s.held.round;
  for(const[side,b]of Object.entries(s.arms)){const arm=vm.arms[side];for(const key of ['up','fo','hand'])loadTransform(arm[key],b[key]);a.fitHand(arm.hand,b.pose.fit.gripR,b.pose.fit.trigger,b.pose.fit.thumb);arm.fromPos.fromArray(b.fromPos);arm.fromQ.fromArray(b.fromQ);arm.hand.userData.pose(b.pose.open,b.pose.index);vm.railGrip(side,b.pose.rail);}
  loadTransform(vm.model.group,s.weapon.group);for(const[n,b]of Object.entries(s.weapon.parts))loadTransform(n.split('/').reduce((o,k)=>o[k],vm.model.parts),b);return x;},
 step(x,c){const r=x.game.rifleman,vm=x.vm;if(c.op==='reset'){vm.resetMotion();return;}
  assignState(r.soldier,c.soldier||{});for(const[k,v]of Object.entries(c.carrier||{}))r.carrier[k]=clone(v);for(const[k,v]of Object.entries(c.weapon||{}))r.cur[k]=clone(v);
  if(Object.hasOwn(c,'id')){if(c.id===null)r.cur.act=null;else{if(!x.registry.has(c.id))x.registry.set(c.id,clone(c.act));else if(c.act)assignState(x.registry.get(c.id),c.act);r.cur.act=x.registry.get(c.id);}}
  if(c.progress!==undefined)r.cur.act.t=c.progress*r.cur.act.dur;r.events.length=0;vm.update(c.dt,r);
 }
};
await exportGolden('infantry/viewaction',()=>{
 const cases=[];let id=0;
 for(const[slot,gl,bare]of [[0,false,false],[0,true,false],[1,false,false],[2,false,false],[3,false,false],[0,false,true]]){
  const init={loadout:'range',seed:1980,slot,gl,bare},probe=adapter.create(init),key=probe.game.rifleman.cur.key;
  const actions={M16A1:['tactical','speed','charge','boltRelease','fa','ia','remedialStuck','remedialDouble','checkMag','checkChamber','inspect'],M203:['reload','open','ia','inspect'],M60:['reload','charge','ia','remedialStuck','barrel','breakBelt','checkChamber','inspect'],M72A2:['extend','arm','collapse','ia','inspect'],M1911A1:['tactical','speed','charge','ia','checkMag','checkChamber','inspect']}[key];
  const commands=[];
  for(const name of actions){
   const token=++id;
   commands.push({dt:0,id:token,act:{name,t:0,dur:1,keys:[]},soldier:{ads:0.5}});
   for(const progress of [0,.07,.16,.28,.45,.57,.68,.81,.94,1])commands.push({dt:[0,1/240,1/60,.05,.2][commands.length%5],progress,soldier:{ads:progress,speed:progress*3,bipod:name==='inspect',stance:name==='inspect'?'prone':'stand'},carrier:{bolt:progress<.57?'locked':'fwd',roundsFired:2}});
   commands.push({dt:0,id:++id,act:{name,t:1,dur:1,keys:[]}}); // same fields, new object: must capture a new transition
   commands.push({dt:0,id:null});
   commands.push({dt:.03});commands.push({dt:.2});
  }
  commands.push({dt:0,id:++id,act:{name:'unknownAction',t:.3,dur:1,keys:[]}});
  commands.push({dt:.07});commands.push({op:'reset'});commands.push({dt:.02});commands.push({dt:.3,id:null});
  cases.push(trace(`${key}/${slot}/${gl}/${bare}`,init,commands,adapter));
 }
 return cases;
});
