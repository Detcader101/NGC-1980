import {T} from './_support/three.mjs';
import {exportGolden,trace,plain,clone,pure} from './_support/common.mjs';
import {transform} from './_support/pose-state.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {createRifleman}=await import('../../../game/js/units/infantry/rifleman.js');
import {digest} from '../geo/_support/digest.mjs';
const {createBodyVM}=await import('../../../game/js/units/infantry/bodyvm.js');
function restore(o,s){o.position.fromArray(s.position);o.scale.fromArray(s.scale);o.visible=s.visible;[o.rotation._x,o.rotation._y,o.rotation._z,o.rotation._order]=s.rotation;[o.quaternion._x,o.quaternion._y,o.quaternion._z,o.quaternion._w]=s.quaternion;}
const adapter={
 create(){const r=createRifleman({loadout:'range',seed:1980,rng:()=>.5}),vm=createViewmodel();r.soldier.ads=1;vm.update(0,r);const body=createBodyVM(vm),pad=vm.arms.R.hand.children.find(o=>o.geometry?.type==='BoxGeometry');return {vm,body,pad,last:{mode:null,pitch:0,climbY:0,speed:0,region:'legL',item:null}};},
 read(x){const {vm,body,pad}=x;vm.root.updateMatrixWorld(true);return {overlay:plain(body),last:plain(x.last),weapon:transform(vm.model.group),pad:transform(pad),arms:Object.fromEntries(['L','R'].map(sd=>{const a=vm.arms[sd],h=a.hand.userData;return [sd,{upper:transform(a.up),forearm:transform(a.fo),hand:transform(a.hand),shoulder:a.sh.toArray(),pole:a.pole.toArray(),open:h.open,index:h.index,rail:h.railAmount,wrist:h.wrist.toArray(),weights:plain(h.activeProfile.shapes.grip.morphTargetInfluences)}]}))};},
 restore(s){const x=this.create();if(s.last.mode)x.body.update(0,s.last);Object.assign(x.body,s.overlay);x.last=clone(s.last);restore(x.vm.model.group,s.weapon);restore(x.pad,s.pad);for(const sd of ['L','R']){const a=x.vm.arms[sd],v=s.arms[sd];for(const [k,p]of [['upper','up'],['forearm','fo'],['hand','hand']])restore(a[p],v[k]);a.sh.fromArray(v.shoulder);a.pole.fromArray(v.pole);x.vm.poseHand(sd,v.open,v.index);x.vm.railGrip(sd,v.rail);}return x;},
 step(x,c){if(c.st)x.last={mode:c.st.mode,pitch:c.st.pitch||0,climbY:c.st.climbY||0,speed:c.st.speed||0,region:c.st.region||'legL',item:c.st.item};x.body.update(c.dt,c.st);}
};
await exportGolden('infantry/bodyvm',()=>{
 const x=adapter.create(),mat=x.pad.material;const cases=[pure('dressing-model','pad',[],{geometry:digest(x.pad.geometry),material:{type:mat.type,color:mat.color.toArray(),flatShading:mat.flatShading},transform:transform(x.pad)})];
 for(const mode of ['ladder','swim','aid'])for(const pitch of [-1.2,0,.7]){
  const steps=[];for(let i=0;i<8;i++)steps.push({dt:[0,1/240,.125,.3][i%4],st:{mode,pitch,climbY:i*.113,speed:i%2?.8:0,region:['legL','armL','armR','head','stomach','thorax','legR','legL'][i],item:i%3?'dress':null}});
  steps.push({dt:1/240,st:null},{dt:.125,st:null},{dt:.3,st:null},{dt:.1,st:{mode:'swim',pitch:-.5,speed:0}},{dt:.1,st:{mode:'ladder',pitch:.3,climbY:-.01}},{dt:.4,st:null});
  cases.push(trace(`${mode}/${pitch}`,{},steps,adapter));
 }
 return cases;
});
