// Low stances use a support plane for body orientation and bounded local residual fits.
// Only translations/residual heights are capped; limb rotations retain the rig's fixed lengths.
import * as T from 'three';
import {stanceLeg,floorPole} from './stancepath.js';
import {setMarineGripProfiles} from './humanfig.js';
const CAP=.32,GRAD=.75,UP=new T.Vector3(0,1,0),DOWN=new T.Vector3(0,-1,0);
const p=new T.Vector3(),a=new T.Vector3(),b=new T.Vector3(),v=new T.Vector3(),d=new T.Vector3(),pole=new T.Vector3(),joint=new T.Vector3(),delta=new T.Vector3();
const shinPoint=new T.Vector3();
const q=new T.Quaternion(),parent=new T.Quaternion(),rootQ=new T.Quaternion(),normal=new T.Vector3(),offset=new T.Vector3();
const clamp=(v,a,b)=>Math.max(a,Math.min(b,v));
function storage(sk){
  if(sk._tmp.lowFit)return sk._tmp.lowFit;
  const names=Object.keys(sk.bones).filter(n=>n!=='root'),quats={};for(const n of names)quats[n]=new T.Quaternion();
  return sk._tmp.lowFit={names,quats,pelvis:new T.Vector3(),weaponP:new T.Vector3(),weaponQ:new T.Quaternion(),cloud:[],count:0,tilt:new T.Quaternion(),feet:[new T.Vector3(),new T.Vector3()],knees:[new T.Vector3(),new T.Vector3()],footQ:[new T.Quaternion(),new T.Quaternion()],handQ:[new T.Quaternion(),new T.Quaternion()],lifts:[0,0],result:{active:false,rotation:new T.Quaternion(),correction:0,maxCorrection:0,gradient:0}};
}
export function fitLowContacts(sk,pose,height){
  const s=storage(sk),B=sk.bones,g=sk.weaponModel?.group,result=s.result;result.active=false;
  if(!height)return false;
  const stance=pose.stanceT<1?(pose.stanceTo==='prone'||pose.stanceFrom==='prone'?'prone':'crouch'):pose.stance;
  if(stance!=='crouch'&&stance!=='prone')return false;
  sk.root.updateMatrixWorld(true);sk.root.getWorldQuaternion(rootQ);s.count=0;
  let valid=true,nonflat=false;
  const raw=point=>{const h=height(point.x,point.z);if(!Number.isFinite(h))valid=false;return h;};
  // The root's floor layer must still be within the same 32 cm authority as standing contact.
  sk.root.getWorldPosition(p);const rootY=p.y,rootHeight=raw(p)-rootY;
  if(!valid||Math.abs(rootHeight)>CAP)return false;
  const add=point=>{let row=s.cloud[s.count];if(!row)row=s.cloud[s.count]={point:new T.Vector3(),x:0,z:0,h:0};s.count++;row.point.copy(point);const h=raw(point);p.copy(point);p.y=h;sk.root.worldToLocal(p);row.x=p.x;row.z=p.z;row.h=p.y;nonflat ||= Math.abs(row.h)>1e-7;};
  for(let i=0;i<2;i++){
    const side=i?'R':'L',foot=B['foot'+side];foot.getWorldPosition(s.feet[i]);sk.root.worldToLocal(s.feet[i]);B['shin'+side].getWorldPosition(s.knees[i]);sk.root.worldToLocal(s.knees[i]);
    foot.getWorldQuaternion(s.footQ[i]);s.footQ[i].premultiply(q.copy(rootQ).invert());
    let sole=Infinity;for(const x of [-.054,.054])for(const z of [-.189,.069]){foot.localToWorld(v.set(x,-.071,z));add(v);sk.root.worldToLocal(v);sole=Math.min(sole,v.y);}s.lifts[i]=(pose.speed||0)>.05?Math.max(0,sole):0;
    B['shin'+side].getWorldPosition(a);foot.getWorldPosition(b);add(v.copy(a).addScaledVector(UP,-.065));
    for(const t of [.25,.5,.75])add(v.lerpVectors(a,b,t).addScaledVector(UP,-.055));
    if(stance==='prone'){B['forearm'+side].getWorldPosition(v);add(v.addScaledVector(UP,-.045));}
  }
  if(stance==='prone')for(const x of [-.13,0,.13]){B.pelvis.localToWorld(v.set(x,-.04,-.19));add(v);}
  if(!valid||!nonflat)return false;
  let mx=0,mz=0,mh=0;for(let i=0;i<s.count;i++){mx+=s.cloud[i].x;mz+=s.cloud[i].z;mh+=s.cloud[i].h;}mx/=s.count;mz/=s.count;mh/=s.count;
  let xx=0,xz=0,zz=0,xh=0,zh=0;for(let i=0;i<s.count;i++){const r=s.cloud[i],x=r.x-mx,z=r.z-mz,h=r.h-mh;xx+=x*x;xz+=x*z;zz+=z*z;xh+=x*h;zh+=z*h;}
  const det=xx*zz-xz*xz;if(det<1e-9)return false;
  let gx=(xh*zz-zh*xz)/det,gz=(zh*xx-xh*xz)/det;const gradient=Math.hypot(gx,gz);if(gradient>GRAD){gx*=GRAD/gradient;gz*=GRAD/gradient;}
  const intercept=mh-gx*mx-gz*mz;if(Math.abs(intercept)>CAP)return false;
  let roughness=0;for(let i=0;i<s.count;i++){const r=s.cloud[i];roughness=Math.max(roughness,Math.abs(r.h-gx*r.x-gz*r.z-intercept));if(roughness>CAP)return false;}
  normal.set(-gx,1,-gz).normalize();s.tilt.setFromUnitVectors(UP,normal);
  let maxCorrection=Math.abs(intercept);
  const sampleWorld=point=>{
    const h=raw(point);p.copy(point);p.y=h;sk.root.worldToLocal(p);const residual=p.y-gx*p.x-gz*p.z-intercept;
    if(Math.abs(residual)>CAP)valid=false;maxCorrection=Math.max(maxCorrection,Math.abs(residual));return h;
  };
  // Validate the rotated footprint before changing any bone. Long prone bodies follow the plane by rotation.
  let lift=0;for(let i=0;i<s.count;i++){v.copy(s.cloud[i].point);sk.root.worldToLocal(v);v.applyQuaternion(s.tilt);v.y+=intercept;sk.root.localToWorld(v);lift=Math.max(lift,sampleWorld(v)+.004-v.y);}
  if(!valid||Math.abs(intercept+lift)>CAP)return false;
  for(const n of s.names)s.quats[n].copy(B[n].quaternion);s.pelvis.copy(B.pelvis.position);if(g){s.weaponP.copy(g.position);s.weaponQ.copy(g.quaternion);}
  const rollback=()=>{for(const n of s.names)B[n].quaternion.copy(s.quats[n]);B.pelvis.position.copy(s.pelvis);if(g){g.position.copy(s.weaponP);g.quaternion.copy(s.weaponQ);}if(sk.state.footContacts)for(const c of sk.state.footContacts)c.active=false;sk.root.updateMatrixWorld(true);result.active=false;return false;};
  B.pelvis.position.applyQuaternion(s.tilt);B.pelvis.position.y+=intercept+lift;B.pelvis.quaternion.premultiply(s.tilt);
  if(g){g.position.applyQuaternion(s.tilt);g.position.y+=intercept+lift;g.quaternion.premultiply(s.tilt);}sk.root.updateMatrixWorld(true);
  maxCorrection=Math.max(maxCorrection,Math.abs(intercept+lift));
  const ny=normal.y,worldNormal=roughness>.001?UP.clone():normal.clone().applyQuaternion(rootQ),worldGX=-worldNormal.x/worldNormal.y,worldGZ=-worldNormal.z/worldNormal.y;
  const supportHeight=(point,r)=>{const px=point.x,py=point.y,pz=point.z;let h=-Infinity;for(const [x,z] of [[0,0],[r,0],[-r,0],[0,r],[0,-r]]){v.set(px+x,py,pz+z);h=Math.max(h,sampleWorld(v)-worldGX*x-worldGZ*z);}return h;};
  const planeAt=(point,h)=>worldNormal.x*point.x+worldNormal.y*h+worldNormal.z*point.z;
  for(let i=0;i<2;i++){
    const side=i?'R':'L',foot=B['foot'+side];foot.getWorldPosition(a);sk.root.worldToLocal(a);s.feet[i].copy(a);B['shin'+side].getWorldPosition(s.knees[i]);sk.root.worldToLocal(s.knees[i]);
    const target=a.clone(),original=a.clone(),rotation=new T.Quaternion();
    for(let iteration=0;iteration<7;iteration++){
      const localHeight=(x,z)=>{v.set(x,0,z);sk.root.localToWorld(v);const h=sampleWorld(v);v.y=h;sk.root.worldToLocal(v);return v.y;};
      const cx=target.x,cz=target.z,hx=(localHeight(cx+.06,cz)-localHeight(cx-.06,cz))/.12,hz=(localHeight(cx,cz+.1)-localHeight(cx,cz-.1))/.2;
      const mag=Math.hypot(hx,hz),scale=mag>GRAD?GRAD/mag:1;normal.set(-hx*scale,1,-hz*scale).normalize();rotation.setFromUnitVectors(UP,normal).multiply(s.footQ[i]);
      let y=-Infinity;for(const x of [-.054,.054])for(const z of [-.189,.069]){offset.set(x,-.071,z).applyQuaternion(rotation);y=Math.max(y,localHeight(target.x+offset.x,target.z+offset.z)-offset.y);}target.y=y+.004+s.lifts[i];
      B['thigh'+side].getWorldPosition(b);sk.root.worldToLocal(b);const dy=b.y-target.y,span=Math.hypot(target.x-b.x,target.z-b.z),reach=Math.sqrt(Math.max(0,.854**2-dy*dy));
      if(span>reach+1e-6&&span>1e-7){target.x=b.x+(target.x-b.x)*reach/span;target.z=b.z+(target.z-b.z)*reach/span;continue;}
      if(stance==='crouch'&&side==='R'&&(pose.speed||0)<.1&&iteration<6){
        B['thigh'+side].getWorldPosition(b);sk.root.localToWorld(v.copy(target));d.subVectors(v,b);const length=d.length();d.normalize();
        const along=(.44**2-.42**2+length**2)/(2*length),radius=Math.sqrt(Math.max(0,.44**2-along**2)),dot=d.dot(worldNormal),minimum=b.dot(worldNormal)+dot*along-radius*Math.sqrt(Math.max(0,1-dot*dot));
        // Test the lowest reachable knee at its new footprint, rather than the old
        // knee's floor layer. A step can put those two footprints on different levels.
        a.copy(worldNormal).addScaledVector(d,-dot).normalize().multiplyScalar(-radius).addScaledVector(d,along).add(b);
        const desired=planeAt(a,supportHeight(a,.065))+.075;
        if(minimum>desired+.001){offset.set(0,0,.04).applyQuaternion(s.tilt);target.x+=offset.x;target.z+=offset.z;continue;}
      }
      break;
    }
    const correction=target.distanceTo(original);if(!valid||correction>CAP)return rollback();maxCorrection=Math.max(maxCorrection,correction);
    let kneeY;for(let iteration=0;iteration<8;iteration++){
      B['shin'+side].getWorldPosition(a);kneeY=planeAt(a,supportHeight(a,.065))+.075;
      const force=stance==='prone'||(side==='R'&&(pose.speed||0)<.1);
      stanceLeg(sk,side,b.copy(target),rotation,s.knees[i],kneeY,force,worldNormal);sk.root.updateMatrixWorld(true);
      B['shin'+side].getWorldPosition(a);foot.getWorldPosition(b);let raise=0;
      for(const t of [.2,.4,.6,.8]){shinPoint.lerpVectors(a,b,t);const need=planeAt(shinPoint,supportHeight(shinPoint,.055))+.059-shinPoint.dot(worldNormal);raise=Math.max(raise,need/(1-t));}
      B['shin'+side].getWorldPosition(shinPoint);raise=Math.max(raise,planeAt(shinPoint,supportHeight(shinPoint,.065))+.075-shinPoint.dot(worldNormal));
      if(raise<.0001)break;kneeY+=raise;
    }
    if(!valid)return rollback();
    const contacts=sk.state.footContacts ||= [{},{}];foot.getWorldPosition(a);Object.assign(contacts[i],{active:true,fitted:true,support:s.lifts[i]<.02,lift:s.lifts[i],x:a.x,y:a.y,z:a.z});
  }
  // Keep the firing hand on the weapon; the other palm supports the low body on uneven ground.
  if(stance==='prone'&&pose.stanceT===1&&g){
    for(let i=0;i<2;i++){
      const side=i?'R':'L',upper=B['upperArm'+side],lower=B['forearm'+side],hand=B['hand'+side];hand.getWorldPosition(a);hand.getWorldQuaternion(s.handQ[i]);
      if(i===0){
        // Plant the supporting elbow first. Choosing a wrist on the floor first can
        // pull the elbow off a downhill surface even though both links can reach it.
        const oldHand=a.clone(),elbow=lower.getWorldPosition(new T.Vector3()),shoulder=upper.getWorldPosition(new T.Vector3());
        const onSphere=(centre,radius,point,pad)=>{for(let n=0;n<4;n++){const h=planeAt(point,supportHeight(point,pad))+(pad+.005),along=clamp(h-centre.dot(worldNormal),-radius,radius);delta.subVectors(point,centre).addScaledVector(worldNormal,-delta.dot(worldNormal));if(delta.lengthSq()<1e-8)delta.set(0,0,1).applyQuaternion(rootQ).addScaledVector(worldNormal,-delta.dot(worldNormal));delta.normalize();point.copy(centre).addScaledVector(worldNormal,along).addScaledVector(delta,Math.sqrt(Math.max(0,radius*radius-along*along)));}};
        onSphere(shoulder,.3,elbow,.045);shinPoint.subVectors(oldHand,elbow).setLength(.27).add(elbow);
        if(shinPoint.y<supportHeight(shinPoint,.04)+.045/ny)onSphere(elbow,.27,shinPoint,.04);
        if(shinPoint.distanceTo(oldHand)<=CAP){
          upper.parent.getWorldQuaternion(parent);upper.quaternion.setFromUnitVectors(DOWN,delta.subVectors(elbow,shoulder).normalize().applyQuaternion(parent.invert()));upper.updateWorldMatrix(false,false);
          upper.getWorldQuaternion(parent);lower.quaternion.setFromUnitVectors(DOWN,delta.subVectors(shinPoint,elbow).normalize().applyQuaternion(parent.invert()));lower.updateWorldMatrix(false,false);
          s.handQ[i].copy(rootQ).multiply(s.tilt).multiply(q.setFromEuler(new T.Euler(-Math.PI/2,Math.PI,0,'YXZ')));lower.getWorldQuaternion(parent);hand.quaternion.copy(parent.invert()).multiply(s.handQ[i]);sk.root.updateMatrixWorld(true);continue;
        }
        shinPoint.set(-.1,0,.12).applyQuaternion(rootQ);shinPoint.add(a);const ground=supportHeight(shinPoint,.04);shinPoint.y=ground+.045/ny;delta.subVectors(shinPoint,a);if(delta.length()>CAP)delta.setLength(CAP);a.add(delta);const floor=supportHeight(a,.04)+.045/ny;if(a.y<floor)a.y=floor;s.handQ[i].copy(rootQ).multiply(s.tilt).multiply(q.setFromEuler(new T.Euler(-Math.PI/2,Math.PI,0,'YXZ')));
      }
      const target=a.clone();let elbowY;
      for(let iteration=0;iteration<6;iteration++){
        lower.getWorldPosition(b);elbowY=planeAt(b,supportHeight(b,.045))+.05;
        upper.getWorldPosition(a);d.subVectors(target,a);let length=clamp(d.length(),.08,.568);d.normalize();const along=(.3**2-.27**2+length**2)/(2*length),radius=Math.sqrt(Math.max(0,.3**2-along**2));
        lower.getWorldPosition(p);pole.copy(p).sub(a).addScaledVector(d,-along);pole.addScaledVector(d,-pole.dot(d)).normalize();floorPole(d,pole,a.dot(worldNormal)+d.dot(worldNormal)*along,radius,elbowY,true,worldNormal);
        joint.copy(a).addScaledVector(d,along).addScaledVector(pole,radius);
        upper.parent.getWorldQuaternion(parent);upper.quaternion.setFromUnitVectors(DOWN,delta.subVectors(joint,a).normalize().applyQuaternion(parent.invert()));upper.updateWorldMatrix(false,false);
        upper.getWorldQuaternion(parent);lower.quaternion.setFromUnitVectors(DOWN,delta.subVectors(target,joint).normalize().applyQuaternion(parent.invert()));lower.updateWorldMatrix(false,false);
        lower.getWorldQuaternion(parent);hand.quaternion.copy(parent.invert()).multiply(s.handQ[i]);sk.root.updateMatrixWorld(true);
      }
    }
    if(!valid)return rollback();
  }
  if(!valid)return rollback();
  // The special-mode cache keeps the fitted base without double-applying aim or hand IK.
  if(sk.state.posture){sk.state.posture.pelvis.copy(B.pelvis.quaternion);sk.state.posturePos.copy(B.pelvis.position);for(const n of ['thighL','shinL','footL','thighR','shinR','footR'])sk.state.posture[n].copy(B[n].quaternion);}
  if(stance==='prone'&&pose.stanceT===1&&sk.person){setMarineGripProfiles(sk,{L:'palm',R:sk.person.gripProfiles.R});sk.state.tpProfileKey='palm|'+(sk.person.gripProfiles.R||'');}
  Object.assign(result,{active:true,correction:intercept+lift,maxCorrection,gradient:Math.min(GRAD,gradient)});result.rotation.copy(s.tilt);sk.state.lowContact=result;
  sk.root.updateMatrixWorld(true);return true;
}
