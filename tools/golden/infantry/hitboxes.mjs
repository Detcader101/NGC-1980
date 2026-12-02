import {T} from './_support/three.mjs';
import {P,poseAdapter} from './_support/pose-state.mjs';
import {exportGolden,pure} from './_support/common.mjs';
await exportGolden('infantry/hitboxes',()=>{
 const cases=[pure('armour','KIT_ARMOUR',[],P.KIT_ARMOUR)];
 for(const stance of ['stand','crouch','prone'])for(const yaw of [0,.8,Math.PI])for(const ads of [0,1]){
  const sk=P.createSkeleton();sk.root.position.set(2,.4,-25);sk.root.rotation.y=yaw;P.poseSkeleton(sk,P.makePose({stance,stanceFrom:stance,stanceTo:stance,ads,aimPitch:.2}),0);const state=poseAdapter.read(sk);
  for(const [bone,p]of [['head',[0,.17,0]],['chest',[0,.06,0]],['spine',[0,.08,0]],['thighL',[0,-.25,0]],['shinR',[0,-.2,0]],['handR',[0,-.07,0]]])for(const kit of [{},{helmet:false,vest:false}]){
   const target=sk.bones[bone].localToWorld(new T.Vector3().fromArray(p));const from=new T.Vector3(target.x,target.y,0);const d=target.clone().sub(from);const max=d.length()+1;d.normalize();const args=[...from.toArray(),...d.toArray(),max,kit];cases.push({name:`${stance}/${yaw}/${ads}/${bone}/${JSON.stringify(kit)}`,input:{state,args},output:P.raycastHitboxes(sk,...args)});
  }
  for(const args of [[2.8,1.6,0,0,0,-1,26,{}],[2,1.4,-50,0,0,-1,100,{}],[2,1.4,0,0,0,-1,1,{}],[2,.5,-25,0,1,0,100,{}]])cases.push({name:`edge/${cases.length}`,input:{state,args},output:P.raycastHitboxes(sk,...args)});
 }return cases;
});
