import {T} from './_support/three.mjs';
import {exportGolden,pure,plain} from './_support/common.mjs';
const {sdfHandGeo,solveArm,createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {createRifleman}=await import('../../../game/js/units/infantry/rifleman.js');
const {attachFittedHandPose}=await import('../../../game/js/units/infantry/handrig.js');
const {transform}=await import('./_support/pose-state.mjs');
await exportGolden('infantry/handfits',()=>{
  const cases=[];
  for(const side of ['L','R'])for(const options of [{gripR:.017,trigger:false},{gripR:.024,trigger:true},{gripR:.029,thumb:'m203'},{gripR:.041,thumb:'law'},{gripR:.024,open:true},{gripR:.024,indexOpen:true}]){
    const input={side,...options},s=sdfHandGeo(input);
    cases.push(pure(`${side}/${JSON.stringify(options)}`,'sdfHandGeo',[input],{w:plain(s.w),tris:s.tris??s.g.index.count/3,attributes:Object.fromEntries(Object.entries(s.g.attributes).map(([k,a])=>[k,plain(a.array)])),index:plain(s.g.index.array)}));
  }
  let vm;
  for(const [slot,gl]of [[0,false],[0,true],[1,false],[2,false],[3,false]]){
    const rifleman=createRifleman({loadout:'range',seed:1980,rng:()=>.5});vm=createViewmodel();
    rifleman.slot=slot;rifleman.glMode=gl;rifleman.soldier.ads=1;vm.update(0,rifleman);vm.root.updateMatrixWorld(true);
    cases.push({name:`fitted-view/${slot}/${gl}`,input:{fn:'createViewmodel.update',loadout:'range',seed:1980,rng:'constant 0.5',slot,gl,ads:1,dt:0},output:{arms:Object.fromEntries(Object.entries(vm.arms).map(([side,a])=>[side,{upper:transform(a.up),forearm:transform(a.fo),hand:transform(a.hand),wrist:a.hand.userData.wrist.toArray()}]))}});
  }
  for(const side of ['L','R']){
    const arm=vm.arms[side],rig=attachFittedHandPose(arm.hand);
    for(const [open,index,rail]of [[0,0,0],[1,1,0],[.4,.7,0],[.4,.7,.5],[0,0,1]]){
      rig.setPose(open,index);rig.setRail(rail);const d=arm.hand.userData;
      cases.push(pure(`morph/${side}/${open}/${index}/${rail}`,'attachFittedHandPose',[{side,profileWrist:d.activeProfile.wrist.toArray(),railWrist:d.rail.wrist.toArray()},open,index,rail],{weights:[...d.activeProfile.shapes.grip.morphTargetInfluences],wrist:d.wrist.toArray()}));
    }
    for(const target of [[0,0,-.5],[.1,-.3,-.3],[0,0,0],[3,2,-4]]){
      arm.hand.position.fromArray(target);const before={upper:transform(arm.up),forearm:transform(arm.fo),hand:transform(arm.hand),shoulder:arm.sh.toArray(),pole:arm.pole.toArray(),wrist:arm.hand.userData.wrist.toArray()};
      solveArm(arm,new T.Vector3(...target));
      cases.push({name:`arm/${side}/${target}`,input:{fn:'solveArm',side,target,constrainHand:false,state:before},output:{upper:transform(arm.up),forearm:transform(arm.fo),hand:transform(arm.hand)}});
    }
  }
  return cases;
});
