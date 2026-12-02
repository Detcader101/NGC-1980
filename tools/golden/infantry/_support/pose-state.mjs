import {T} from './three.mjs';
import {plain,clone} from './common.mjs';
export const P=await import('../../../../game/js/units/infantry/soldiermodel.js');
const {setMarineGripProfiles}=await import('../../../../game/js/units/infantry/humanfig.js');
export function encodeMath(v){
  if(v instanceof T.Vector3)return{$math:'DVec3',value:v.toArray()};
  if(v instanceof T.Quaternion)return{$math:'DQuat',value:v.toArray()};
  if(v instanceof T.Matrix4)return{$math:'DMat4',value:v.toArray()};
  if(Array.isArray(v))return v.map(encodeMath);
  if(v&&typeof v==='object')return Object.fromEntries(Object.entries(v).map(([k,x])=>[k,encodeMath(x)]));
  return v;
}
export function decodeMath(v){
  if(v?.$math==='DVec3')return new T.Vector3().fromArray(v.value);
  if(v?.$math==='DQuat')return new T.Quaternion().fromArray(v.value);
  if(v?.$math==='DMat4')return new T.Matrix4().fromArray(v.value);
  if(Array.isArray(v))return v.map(decodeMath);
  if(v&&typeof v==='object')return Object.fromEntries(Object.entries(v).map(([k,x])=>[k,decodeMath(x)]));
  return v;
}
export const transform = b => ({position:b.position.toArray(),quaternion:b.quaternion.toArray(),rotation:b.rotation.toArray(),scale:b.scale.toArray(),visible:b.visible});
function partTransforms(parts){const out={};const visit=(v,path)=>{if(v?.isObject3D){out[path]=transform(v);return;}if(v&&typeof v==='object'&&!v.isVector3&&!v.isQuaternion)for(const[k,x]of Object.entries(v))visit(x,path?path+'/'+k:k);};visit(parts,'');return out;}
function restoreTransform(b,s){
  b.position.fromArray(s.position);b.scale.fromArray(s.scale);b.visible=s.visible;
  // Preserve both authored Euler and quaternion values. Going round an inverse
  // trigonometric conversion on restore would itself add a numerical operation.
  [b.rotation._x,b.rotation._y,b.rotation._z,b.rotation._order]=s.rotation;
  [b.quaternion._x,b.quaternion._y,b.quaternion._z,b.quaternion._w]=s.quaternion;
}
export function heightSampler(spec={}){
  if(spec.kind==='none')return null;
  let calls=0;
  return(x,z)=>{calls++;if(spec.kind==='nan'||spec.failAt&&calls>=spec.failAt)return NaN;if(spec.kind==='infinity')return Infinity;if(spec.kind==='unreachable')return 100;return(spec.base||0)+(spec.x||0)*x+(spec.z||0)*z+(spec.step&&((spec.splitX?x:z)<(spec.at??-.15))?spec.step:0);};
}
export const poseAdapter={
  create(init){return init.figure?P.buildMarine({detail:init.detail||'low',seed:2,weapon:init.weapon||'M16A1',variation:false}):P.createSkeleton();},
  read(sk){sk.root.updateMatrixWorld(true);return{bones:Object.fromEntries(Object.entries(sk.bones).map(([n,b])=>[n,{...transform(b),world:b.matrixWorld.toArray()}])),state:encodeMath(sk.state),...(sk.person?{profiles:plain(sk.person.gripProfiles)}:{}),...(sk.weaponModel?{weapon:{group:transform(sk.weaponModel.group),parts:partTransforms(sk.weaponModel.parts)}}:{})};},
  restore(s,init){const sk=this.create(init);if(s.profiles)setMarineGripProfiles(sk,s.profiles);for(const [n,b]of Object.entries(s.bones))restoreTransform(sk.bones[n],b);sk.state=decodeMath(s.state);if(s.weapon){restoreTransform(sk.weaponModel.group,s.weapon.group);for(const[n,b]of Object.entries(s.weapon.parts))restoreTransform(n.split('/').reduce((o,k)=>o[k],sk.weaponModel.parts),b);}sk.root.updateMatrixWorld(true);return sk;},
  step(sk,c){if(c.root){if(c.root.position)sk.root.position.fromArray(c.root.position);if(c.root.yaw!==undefined)sk.root.rotation.y=c.root.yaw;}P.poseSkeleton(sk,P.makePose(c.pose),c.dt,heightSampler(c.terrain));},
};
