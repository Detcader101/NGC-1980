import {T} from './_support/three.mjs';
import {P,poseAdapter,transform} from './_support/pose-state.mjs';
import {exportGolden,pure,trace,plain} from './_support/common.mjs';
const {handSocket}=await import('../../../game/js/units/infantry/handposes.js');
const {tpGripFrame}=await import('../../../game/js/units/infantry/handkit.js');
const {buildHand}=await import('../../../game/js/units/infantry/handrig.js');
function posedHands(sk){
  sk.root.updateMatrixWorld(true);
  return sk.person.meshes.map(m=>({lod:m.geometry.userData.lod,hands:Object.fromEntries(['L','R'].map(side=>{
    const si=m.geometry.attributes.skinIndex,sw=m.geometry.attributes.skinWeight,bi=P.BONES.findIndex(b=>b[0]==='hand'+side),points=[];
    for(let i=0;i<si.count;i++){let weight=0;for(let k=0;k<4;k++)if(si.getComponent(i,k)===bi)weight+=sw.getComponent(i,k);if(weight>.99)points.push(sk.weaponModel.group.worldToLocal(m.localToWorld(m.getVertexPosition(i,new T.Vector3()))).toArray());}
    return[side,points];
  }))}));
}
await exportGolden('infantry/grips',()=>{
  const cases=[];
  for(const profile of [null,'palm','tube28','tube41'])cases.push(pure(`frame/${profile}`,'tpGripFrame',[profile],tpGripFrame(profile)));
  for(const weapon of ['M16A1','M60','M1911A1','M72A2'])for(const side of ['L','R'])for(const anchor of ['fore','grip'])for(const launcher of [false,true]){const s=handSocket(weapon,side,anchor,launcher);cases.push(pure(`socket/${weapon}/${side}/${anchor}/${launcher}`,'handSocket',[weapon,side,anchor,launcher],s?{...s,rotation:s.rotation.toArray()}:null));}
  for(const [weapon,cls]of [['M16A1','rifle'],['M16A1/M203','rifle'],['M16A1/M203','gl'],['M60','mg'],['M72A2','law'],['M1911A1','pistol']]){
    const sk=P.buildMarine({detail:'high',seed:2,weapon,variation:false});sk.root.position.set(1,.2,-2);sk.root.rotation.y=.35;
    const pose=P.makePose({cls,ads:1,weaponState:{law:1,lawSights:1,bipod:0}});P.poseSkeleton(sk,pose,0);
    cases.push({name:`fitted/${weapon}/${cls}`,input:{fn:'buildMarine+poseSkeleton',options:{detail:'high',seed:2,weapon,variation:false},root:{position:[1,.2,-2],yaw:.35},pose,dt:0},output:{rig:poseAdapter.read(sk),anchors:plain(sk.weaponModel.anchors),surfaces:posedHands(sk)}});
  }
  cases.push(trace('care releases and regrips',{figure:true,weapon:'M16A1/M203'},[{dt:0,pose:{ads:1}},{dt:.1,pose:{hands:{L:[-.1,.2,-.56],R:[.12,.22,-.54]},sling:1}},{dt:.2,pose:{hands:{L:[-.1,.2,-.56],R:[.12,.22,-.54]},sling:1}},{dt:.1,pose:{}},{dt:.2,pose:{ads:1}}],poseAdapter));
  for(const side of ['L','R']){
    const hand=buildHand(side),d=hand.userData;
    for(const [open,index]of [[0,0],[1,1],[0,1],[.4,.7]]){
      d.pose(open,index);hand.updateMatrixWorld(true);const meshes=[];
      hand.traverse(m=>{if(m.isSkinnedMesh){m.skeleton.update();const points=[];for(let i=0;i<m.geometry.attributes.position.count;i++)points.push(m.getVertexPosition(i,new T.Vector3()).toArray());meshes.push({points,bind:m.bindMatrix.toArray(),bones:m.skeleton.bones.map(transform)});}});
      cases.push(pure(`articulated/${side}/${open}/${index}`,'buildHand+pose',[side,open,index],{wrist:d.wrist?.toArray()||null,meshes}));
    }
  }
  return cases;
});
