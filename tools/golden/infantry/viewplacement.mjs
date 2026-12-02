import './_support/view-placement-state.mjs';
import {T} from './_support/three.mjs';
import {riflemanAdapter,readWeapon} from './_support/state.mjs';
import {exportGolden,trace,plain,clone,assignState,pure} from './_support/common.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const keys=['t','kick','lag','motion','flashT','boltT','swapY','lastYaw','lastPitch','idleTime'];
function state(vm){return {...Object.fromEntries(keys.filter(k=>vm[k]!==undefined).map(k=>[k,plain(vm[k])])),flashPending:vm.__nativePlacement().flashPending,shots:vm.animation.shots,landings:vm.animation.landings};}
function load(vm,v){for(const k of keys)if(Object.hasOwn(v,k))vm[k]=clone(v[k]);else delete vm[k];vm.__nativePlacement().flashPending=v.flashPending;vm.animation.shots=v.shots;vm.animation.landings=v.landings;}
const adapter={
 create(init){const game=riflemanAdapter.create(init);game.rifleman.slot=init.slot;game.rifleman.glMode=init.gl;const vm=createViewmodel();vm.update(0,game.rifleman);return {game,vm};},
 read(x){const p=x.vm.__nativePlacement();return {game:riflemanAdapter.read(x.game),motion:state(x.vm),placement:{values:[...p.values],position:p.basePos.toArray(),quaternion:p.baseQ.toArray()},sight:plain(x.vm.model.sight),cls:x.vm.cls};},
 restore(v,init){const game=riflemanAdapter.restore(v.game,init),vm=createViewmodel();vm.update(0,game.rifleman);load(vm,v.motion);const p=vm.__nativePlacement();p.values.splice(0,p.values.length,...v.placement.values);p.basePos.fromArray(v.placement.position);p.baseQ.fromArray(v.placement.quaternion);return {game,vm};},
 step(x,c){if(c.op==='reset'){x.vm.resetMotion();return;}if(c.op==='render'){x.vm.render({xr:{isPresenting:false},autoClear:true,clearDepth(){},render(){}},new T.PerspectiveCamera(75,1,.1,100));return;}const r=x.game.rifleman;assignState(r.soldier,c.soldier||{});r.swap=c.swap||null;r.cur.act=c.active?{name:'inspect',t:.2,dur:1,keys:[],ctx:{}}:null;x.vm.enqueueEvents((c.events||[]).map(clone));r.events.length=0;x.vm.update(c.dt,r);}
};
await exportGolden('infantry/viewplacement',()=>{
 const cases=[];
 for(const[slot,gl]of [[0,false],[0,true],[1,false],[2,false],[3,false]]){
  const commands=[];for(let i=0;i<48;i++){
   const shot={e:'wpn',weapon:gl?'M203':['M16A1','M60','M72A2','M1911A1'][slot],ev:{e:'shot'}};
   commands.push({dt:[0,1/240,1/60,.125,.5,2][i%6],soldier:{ads:i%3/2,lower:i%11===0?.7:0,stanceFrom:i%4?'stand':'prone',stanceTo:i%4?'prone':'stand',stanceT:i%9/8,gait:['idle','walk','run','sprint'][i%4],gaitPhase:i*.41,breathPhase:i*.23,breathDepth:.4,camYaw:i*.17-3.2,camPitch:.3*Math.sin(i),aimYaw:i*.17-3.1,aimPitch:.2*Math.cos(i),yaw:i*.13,vel:{x:Math.sin(i)*3,y:0,z:-2},speed:i%5?3:0,sprinting:i%4===3,bipod:i%8===0,lean:i%3-1},active:i%7===0,swap:i%13===0?{phase:'in',t:.31,outDur:.2,dur:.5}:i%13===1?{phase:'out',t:.1,outDur:.2,dur:.5}:null,events:i%9===0?[shot,{e:'body',ev:{e:'land',v:i%2?-5:0}}]:i%7===0?[{e:'wpn',weapon:'other',ev:{e:'shot'}}]:[]});
   if(i%12===3)commands.push({op:'render'});if(i===25)commands.push({op:'reset'});
  }
  cases.push(trace(`${slot}/${gl}`,{loadout:'range',seed:1980,slot,gl},commands,adapter));
 }
 const vm=createViewmodel();for(const ads of [0,.2,.5,1])cases.push(pure(`fov/${ads}`,'fov',[75,ads],vm.fov(75,ads)));
 return cases;
});
