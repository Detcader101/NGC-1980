// Grounded stance choreography. Targets are in the upright actor's frame, lengths in metres.
import * as T from 'three';
const clamp=(x,a,b)=>Math.max(a,Math.min(b,x)),smooth=t=>t*t*(3-2*t);
const e=new T.Euler(),q=new T.Quaternion(),q2=new T.Quaternion(),parent=new T.Quaternion(),rootQ=new T.Quaternion();
const hip=new T.Vector3(),dir=new T.Vector3(),pole=new T.Vector3(),knee=new T.Vector3(),delta=new T.Vector3(),up=new T.Vector3(),across=new T.Vector3(),down=new T.Vector3(0,-1,0);
const targets=[new T.Vector3(),new T.Vector3()],rotations=[new T.Quaternion(),new T.Quaternion()];
const fka=new T.Vector3(),fkb=new T.Vector3(),ra=new T.Quaternion(),rb=new T.Quaternion(),offset=new T.Vector3();
const ka=new T.Vector3(),kb=new T.Vector3(),hints=[new T.Vector3(),new T.Vector3()];
const ha=new T.Vector3(),hb=new T.Vector3();
const tucked=new T.Vector3(),tuckedKnee=new T.Vector3(),tuckedRotation=new T.Quaternion();
const turn=v=>q2.setFromEuler(e.set(v[0],v[1],v[2],'YXZ'));
const order=['stand','crouch','prone'];
export function stanceRoute(from,to,t){
  const a=order.indexOf(from),b=order.indexOf(to);
  if(a<0||b<0||a===b||t>=1)return null;
  const path=a+(b-a)*clamp(t,0,1),low=path<=1;
  const phase=low?path:path-1,envelope=x=>smooth(clamp(x/.5,0,1))*(1-smooth(clamp((x-.5)/.5,0,1)));
  return {from:low?'stand':'crouch',to:low?'crouch':'prone',t:phase,weight:Math.abs(a-b)>1?Math.max(envelope(t),envelope(phase)):envelope(t),knee:null};
}
function ankle(p,side,out,rotation,joint,hipPoint){
  q.copy(turn(p.e.pelvis));
  out.set(side==='L'?-.095:.095,-.06,0).applyQuaternion(q).add(offset.fromArray(p.pos));
  hipPoint.copy(out);
  q.multiply(turn(p.e['thigh'+side]));
  out.add(offset.set(0,-.44,0).applyQuaternion(q));
  joint.copy(out);q.multiply(turn(p.e['shin'+side]));
  out.add(offset.set(0,-.42,0).applyQuaternion(q));
  rotation.copy(q).multiply(turn(p.e['foot'+side]));
}
// Select the closest knee pole on its two-link circle which keeps the joint above the floor.
// This folds the leg sideways as it tucks, rather than sweeping a straight leg through the ground.
export function floorPole(direction,desired,centreY,radius,floorY,exact=false,axis=null){
  const dotAxis=axis?direction.dot(axis):direction.y,vertical=Math.sqrt(Math.max(0,1-dotAxis*dotAxis));
  if(vertical<1e-7||radius<1e-7)return desired;
  if(axis)up.copy(axis);else up.set(0,1,0);up.addScaledVector(direction,-dotAxis).normalize();
  const want=clamp((floorY-centreY)/(radius*vertical),-1,1),dot=desired.dot(up);
  if(!exact&&dot>=want)return desired;
  across.copy(desired).addScaledVector(up,-dot);
  if(across.lengthSq()<1e-10)across.crossVectors(direction,up);
  across.normalize();return desired.copy(up).multiplyScalar(want).addScaledVector(across,Math.sqrt(1-want*want));
}
export function stanceLeg(sk,side,target,rotation,hint=null,kneeY=null,contact=false,axis=null){
  const B=sk.bones,upper=B['thigh'+side],lower=B['shin'+side],foot=B['foot'+side];
  sk.root.updateMatrixWorld(true);sk.root.getWorldQuaternion(rootQ);
  upper.getWorldPosition(hip);sk.root.localToWorld(target);
  let length=dir.subVectors(target,hip).length();dir.normalize();length=clamp(length,.08,.858);
  target.copy(hip).addScaledVector(dir,length);
  const along=(.44*.44-.42*.42+length*length)/(2*length),height=Math.sqrt(Math.max(0,.44*.44-along*along));
  if(hint){pole.copy(hint);sk.root.localToWorld(pole);pole.sub(hip).addScaledVector(dir,-along);}
  else pole.set(side==='L'?-.25:.25,0,-1).applyQuaternion(rootQ);
  pole.addScaledVector(dir,-pole.dot(dir)).normalize();
  floorPole(dir,pole,axis?hip.dot(axis)+dir.dot(axis)*along:hip.y+dir.y*along,height,kneeY??sk.root.position.y+.075,contact,axis);
  knee.copy(hip).addScaledVector(dir,along).addScaledVector(pole,height);
  upper.parent.getWorldQuaternion(parent);upper.quaternion.setFromUnitVectors(down,delta.subVectors(knee,hip).normalize().applyQuaternion(parent.invert()));upper.updateWorldMatrix(false,false);
  upper.getWorldQuaternion(parent);lower.quaternion.setFromUnitVectors(down,delta.subVectors(target,knee).normalize().applyQuaternion(parent.invert()));lower.updateWorldMatrix(false,false);
  lower.getWorldQuaternion(parent);foot.quaternion.copy(parent.invert()).multiply(rootQ).multiply(rotation);
}
export function tuckLegs(sk,route,a,b,standingTargets){
  const t=smooth(route.t),legs=t;
  // An early press-up creates room for the knees; the reverse drop lowers the chest before unfolding.
  if(route.to==='prone')sk.bones.pelvis.position.y+=.06*Math.sin(Math.PI*route.t)**2;
  sk.root.updateMatrixWorld(true);
  for(let i=0;i<2;i++){
    const side=i?'R':'L';ankle(a,side,fka,ra,ka,ha);ankle(b,side,fkb,rb,kb,hb);
    if(i===0&&route.to==='prone')route.knee=offset.lerpVectors(ha,ka,.4).toArray();
    if(route.from==='stand'){fka.copy(standingTargets[i]);ra.identity();}
    targets[i].lerpVectors(fka,fkb,legs);rotations[i].slerpQuaternions(ra,rb,t);
    hints[i].lerpVectors(ka,kb,legs);
    if(route.to==='prone'){
      sk.bones['thigh'+side].getWorldPosition(hip);sk.root.worldToLocal(hip);
      const fold=Math.sin(Math.PI*route.t)**2,kneeZ=hip.z-Math.sqrt(Math.max(.01,.44**2-(hip.y-.075)**2));
      tucked.set(i?.095:-.095,.205,kneeZ+Math.sqrt(.42**2-.13**2));
      tuckedKnee.set(i?.13:-.13,.075,kneeZ);
      targets[i].lerp(tucked,fold);hints[i].lerp(tuckedKnee,fold);
      tuckedRotation.setFromEuler(e.set(-1,0,0));rotations[i].slerp(tuckedRotation,fold);
    }
    let bottom=Infinity;
    for(const x of [-.054,.054])for(const z of [-.189,.069])bottom=Math.min(bottom,offset.set(x,-.071,z).applyQuaternion(rotations[i]).y);
    targets[i].y=Math.max(targets[i].y,.004-bottom);
  }
  for(let i=0;i<2;i++)stanceLeg(sk,i?'R':'L',targets[i],rotations[i],hints[i]);
}
