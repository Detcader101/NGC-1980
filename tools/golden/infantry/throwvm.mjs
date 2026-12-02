import './_support/throw-state.mjs';
import {T} from './_support/three.mjs';
import {exportGolden,trace,plain,clone} from './_support/common.mjs';
import {transform} from './_support/pose-state.mjs';
import {digest} from '../geo/_support/digest.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {createRifleman}=await import('../../../game/js/units/infantry/rifleman.js');
const {createThrowVM}=await import('../../../game/js/units/infantry/throwvm.js');
function restore(o,s){o.position.fromArray(s.position);o.scale.fromArray(s.scale);o.visible=s.visible;[o.rotation._x,o.rotation._y,o.rotation._z,o.rotation._order]=s.rotation;[o.quaternion._x,o.quaternion._y,o.quaternion._z,o.quaternion._w]=s.quaternion;}
function list(x){const a=[];x.tv.held.traverse(o=>a.push(o));a.push(x.tv.__inspect().ringL,x.tv.__inspect().flySpoon);return a;}
const adapter={
 create(){const r=createRifleman({loadout:'range',seed:1980,rng:()=>.5}),vm=createViewmodel();r.soldier.ads=1;vm.update(0,r);const tv=createThrowVM(vm);return {vm,tv};},
 read(x){const {vm,tv}=x,d=tv.__inspect();vm.root.updateMatrixWorld(true);return {k:tv.k,rel:tv.rel.toArray(),time:vm.t,flyVelocity:d.fsV.toArray(),flyPhysics:plain(d.fsW),weapon:transform(vm.model.group),objects:list(x).map(transform),top:tv.smoke.userData.top.material.color.toArray(),arms:Object.fromEntries(['L','R'].map(sd=>{const a=vm.arms[sd];return [sd,{upper:transform(a.up),forearm:transform(a.fo),hand:transform(a.hand),shoulder:a.sh.toArray(),pole:a.pole.toArray()}]}))};},
 restore(s){const x=this.create(),d=x.tv.__inspect();x.tv.k=s.k;x.tv.rel.fromArray(s.rel);x.vm.t=s.time;d.fsV.fromArray(s.flyVelocity);for(const k of Object.keys(d.fsW))delete d.fsW[k];Object.assign(d.fsW,s.flyPhysics);restore(x.vm.model.group,s.weapon);for(const [i,o]of list(x).entries())restore(o,s.objects[i]);x.tv.smoke.userData.top.material.color.fromArray(s.top);for(const sd of ['L','R']){const a=x.vm.arms[sd],v=s.arms[sd];for(const [k,p]of [['upper','up'],['forearm','fo'],['hand','hand']])restore(a[p],v[k]);a.sh.fromArray(v.shoulder);a.pole.fromArray(v.pole);}return x;},
 step(x,c){if(c.op==='spoon')x.tv.spoon();else{x.vm.t+=c.dt;x.tv.update(c.dt,c.st,c.lower||false);}}
};
await exportGolden('infantry/throwvm',()=>{
 const x=adapter.create(),objects=list(x);const cases=[{name:'display-model',input:{fn:'model'},output:objects.map(o=>({name:o.name,parent:objects.indexOf(o.parent),transform:transform(o),...(o.isMesh?{geometry:digest(o.geometry),material:{color:o.material.color.toArray(),flatShading:o.material.flatShading,type:o.material.type}}:{})}))}];
 for(const kind of ['frag','smoke'])for(const under of [false,true]){
  const steps=[];for(const phase of ['draw','pin','ready','cook','throw','recover'])for(const p of [0,.4499,.5,.55,.7,1]){if(phase==='cook'&&p===0)steps.push({op:'spoon'});steps.push({dt:[0,1/240,.125,.3][steps.length%4],st:{kind,phase,p,under,cooked:true,smokeCol:[.2,.6,.4]}});}
  steps.push({dt:.1,st:null,lower:true},{dt:.6,st:null},{dt:1,st:null});cases.push(trace(`${kind}/${under}`,{},steps,adapter));
 }
 return cases;
});
