// Inspect production cabin passengers, LOD cost, fitted hand/weapon coexistence and pose lifecycle.
import assert from 'node:assert/strict';
import {register} from 'node:module';
import {createTerrainProbe} from './infantryterrainmeasure.mjs';
register('data:text/javascript,'+encodeURIComponent(`export async function resolve(s,c,n){return s==='three'?{url:${JSON.stringify(new URL('../game/vendor/three.module.min.js',import.meta.url).href)},shortCircuit:true}:n(s,c);}`));
const T=await import('three');
const H=await import('../game/js/units/infantry/humanfig.js');
const {buildMarine}=await import('../game/js/units/air/rotary/figures.js');
const f=buildMarine({variant:2}),point=new T.Vector3();
f.pose('seated');f.group.updateMatrixWorld(true);
const camera=new T.PerspectiveCamera();camera.position.set(0,1.5,2);camera.updateMatrixWorld(true);f.group.traverse(o=>{if(o.isLOD)o.update(camera)});
const person=f.group.children.find(g=>g.name==='soldier');assert.ok(person,'seated passenger uses production rig');
let hands=0,weapons=0,minY=Infinity,maxY=-Infinity,skinMeshes=0;
f.group.traverseVisible(m=>{if(m.name==='M16A1')weapons++;if(m.isMesh){if(m.isSkinnedMesh){skinMeshes++;const p=m.geometry.attributes.position;for(let i=0;i<p.count;i++){m.getVertexPosition(i,point);point.applyMatrix4(m.matrixWorld);minY=Math.min(minY,point.y);maxY=Math.max(maxY,point.y);}}}if(m.name==='handL'||m.name==='handR')hands++;});
console.log('seated',JSON.stringify({hands,weapons,skinMeshes,minY,maxY,children:f.group.children.length}));
assert.equal(skinMeshes,1);assert.equal(hands,2);assert.equal(weapons,1);assert.ok(minY>=-.01, `passenger floor clearance ${minY}`);
const children=f.group.children.length;
for(const state of ['stand','seated','walk','seated','dead','stand']){f.pose(state);assert.equal(person.visible,state==='seated');assert.equal(f.group.children.length,children,'no repeated allocation');}
for(const lod of Object.keys(H.LODS)){const g=H.marineGeometry({lod,face:0,sleeves:'rolled',vest:true,helmet:true,pack:false});assert.ok(g.index.count>0);console.log('LOD',lod,g.userData.tris);}
console.log('PASS cabin rig visibility, reuse and per-tier triangle census');
// Blink targets and build variants stay shared while animation weights stay per person.
const SM=await import('../game/js/units/infantry/soldiermodel.js');
const a=SM.buildMarine({seed:2,detail:'high'}),b=SM.buildMarine({seed:3,detail:'high'});
let maximum=0,minimum=1,different=0;
for(let i=0;i<520;i++){
 for(const sk of [a,b])SM.poseSkeleton(sk,SM.makePose({}),.01);
 const x=a.person.meshes[0].morphTargetInfluences[0],y=b.person.meshes[0].morphTargetInfluences[0];
 assert.ok(Number.isFinite(x+y));maximum=Math.max(maximum,x);minimum=Math.min(minimum,x);if(Math.abs(x-y)>.2)different++;
}
assert.ok(maximum>.95&&minimum<.15&&different>10,'both an open and closed phase, asynchronously per person');
const compact=H.marineGeometry({lod:'near',build:0,face:0,vest:false,helmet:false}),broad=H.marineGeometry({lod:'near',build:1,face:0,vest:false,helmet:false});
assert.notEqual(compact,broad);assert.equal(compact,H.marineGeometry({lod:'near',build:-100,face:0,vest:false,helmet:false}),'build selection is clamped to the finite set');
console.log('PASS asynchronous finite lid cycle and bounded shared build variants',JSON.stringify({minimum,maximum,different}));
// A seated bare M16 uses a real support grasp; the torso must be able to reach it.
SM.poseSkeleton(a,SM.makePose({seat:true}),0);a.root.updateMatrixWorld(true);
for(const side of ['L','R'])for(const m of a.person.meshes){
 const g=m.geometry,si=g.attributes.skinIndex,sw=g.attributes.skinWeight,bi=SM.BONES.findIndex(b=>b[0]==='hand'+side);let nearest=Infinity,inside=0,contacts=0;
 for(let i=0;i<si.count;i++){
  let weight=0;for(let k=0;k<4;k++)if(si.getComponent(i,k)===bi)weight+=sw.getComponent(i,k);if(weight<.99)continue;
  m.getVertexPosition(i,point);m.localToWorld(point);a.weaponModel.group.worldToLocal(point);if(point.z<-.425||point.z>-.17)continue;
  const distance=Math.hypot(point.x,point.y+.072)-.028;nearest=Math.min(nearest,Math.abs(distance));if(distance<-.003)inside++;if(Math.abs(distance)<.003)contacts++;
 }
 assert.equal(inside,0);assert.ok(nearest<.004&&contacts>0,`${m.name} seated support hand must contact the handguard`);
 console.log('PASS seated support grasp',JSON.stringify({side,lod:g.userData.lod,nearest,contacts,inside}));
}
SM.poseSkeleton(a,SM.makePose({}),0);assert.equal(a.person.gripProfiles.L,null,'standing restores original support profile');assert.equal(a.person.gripProfiles.R,null,'standing restores original firing profile');
// Near squad stature varies through the torso; arm/leg links and floor datum stay fixed.
const heights=[];
for(let seed=0;seed<5;seed++){
 const sk=SM.buildMarine({seed,detail:'low',weapon:'M16A1',helmet:false});sk.person.idle=false;SM.poseSkeleton(sk,SM.makePose({}),0);sk.root.updateMatrixWorld(true);
 let top=-Infinity,bottom=Infinity;
 for(const m of sk.person.meshes)for(let i=0;i<m.geometry.attributes.position.count;i++){m.getVertexPosition(i,point);top=Math.max(top,point.y);bottom=Math.min(bottom,point.y);}
 for(const side of ['L','R'])for(const [a,b,length]of [['thigh','shin',.44],['shin','foot',.42],['upperArm','forearm',.3],['forearm','hand',.27]]){
  const pa=sk.bones[a+side].getWorldPosition(new T.Vector3()),pb=sk.bones[b+side].getWorldPosition(new T.Vector3());assert.ok(Math.abs(pa.distanceTo(pb)-length)<1e-6);
 }
 assert.ok(top>1.6469&&top<1.8665&&bottom>-.01);heights.push(top);
 SM.poseSkeleton(sk,SM.makePose({seat:true}),0);sk.root.updateMatrixWorld(true);
 for(const side of ['L','R'])for(const m of sk.person.meshes){
  const g=m.geometry,si=g.attributes.skinIndex,sw=g.attributes.skinWeight,bi=SM.BONES.findIndex(b=>b[0]==='hand'+side);let contacts=0,inside=0;
  for(let i=0;i<si.count;i++){let w=0;for(let k=0;k<4;k++)if(si.getComponent(i,k)===bi)w+=sw.getComponent(i,k);if(w<.99)continue;m.getVertexPosition(i,point);m.localToWorld(point);sk.weaponModel.group.worldToLocal(point);if(point.z<-.425||point.z>-.17)continue;const distance=Math.hypot(point.x,point.y+.072)-.028;if(distance<-.003)inside++;if(Math.abs(distance)<.003)contacts++;}
  assert.equal(inside,0);assert.ok(contacts>0,'all stature variants restore reachable seated carry');
 }
 SM.poseSkeleton(sk,SM.makePose({}),0);
 for(const stance of ['crouch','prone'])for(const yaw of [0,.8,-1.7]){
  const floor=(x,z)=>x>0?.18:0;sk.root.rotation.y=yaw;
  SM.poseSkeleton(sk,SM.makePose({stance,stanceFrom:stance,stanceTo:stance}),0,floor);
  const contact=createTerrainProbe(T,sk)(floor,stance);
  assert.ok(contact.fit?.active&&contact.fit.maxCorrection<=.320001&&contact.minGap>=-.002,`stature${seed}: ${stance} split step yaw${yaw} preserves bounded contact`);
 }
 sk.root.rotation.y=0;SM.poseSkeleton(sk,SM.makePose({}),0);

}
assert.ok(Math.max(...heights)-Math.min(...heights)>.11);console.log('PASS near squad bounded stature and fixed links',JSON.stringify(heights));
console.log('PASS all five stature variants preserve crouch/prone split-step contacts at three yaws (30 cases)');
// Float-coat recognition must survive the actual instanced deck tiers, not just
// the studio's near/crew geometry. Probe all four reflective torso patches.
for(const lod of ['mid','crowd','far']){
 const g=H.personGeometry('deck',{lod,face:0}),p=g.attributes.position,c=g.attributes.color,paint=g.attributes.aPaint,bands=[],host=[],colour=new T.Color(0xb4b6a9),closest=new T.Vector3();
 for(let j=0;j<g.index.count;j+=3){
  const ids=[g.index.getX(j),g.index.getX(j+1),g.index.getX(j+2)];
  if(ids.every(i=>paint.getX(i)>.5)&&ids.some(i=>p.getY(i)>1&&p.getY(i)<1.45))host.push(new T.Triangle(...ids.map(i=>new T.Vector3().fromBufferAttribute(p,i))));
 }
 let maxGap=0;
 for(const y of [1.11,1.33])for(const side of [-1,1]){
  let count=0;
  for(let i=0;i<p.count;i++){
   const x=p.getX(i),r=c.getX(i),gg=c.getY(i),b=c.getZ(i);
   if(Math.abs(p.getY(i)-y)<.02&&x*side>.02&&x*side<.18&&p.getZ(i)<0&&Math.max(Math.abs(r-colour.r),Math.abs(gg-colour.g),Math.abs(b-colour.b))<1e-6){
    count++;point.fromBufferAttribute(p,i);let gap=Infinity;for(const triangle of host){triangle.closestPointToPoint(point,closest);gap=Math.min(gap,closest.distanceTo(point));}maxGap=Math.max(maxGap,gap);
   }
  }
  assert.ok(count>=3,`${lod}: reflective float-coat patch survives on side${side}, height${y}`);bands.push(count);
 }
 assert.ok(maxGap<.0025,`${lod}: tape follows actual coat surface, maximum gap${maxGap}`);
 console.log('PASS production deck reflective bands',JSON.stringify({lod,triangles:g.userData.tris,bands,maxGap}));
}
// Sewn patches must also follow the baked crew poses, including a bent torso.
for(const lod of ['mid','crowd','far'])for(const pose of ['stand','seated','kneel']){
 const g=H.crewPerson('deck',pose,{detail:lod,face:0,arms:'point'}),p=g.attributes.position,c=g.attributes.color,a=g.attributes.aPaint,host=[],closest=new T.Vector3();
 for(let j=0;j<g.index.count;j+=3){const ids=[g.index.getX(j),g.index.getX(j+1),g.index.getX(j+2)];if(ids.every(i=>a.getX(i)>.5))host.push(new T.Triangle(...ids.map(i=>new T.Vector3().fromBufferAttribute(p,i))));}
 const gaps=[];
 for(const hex of [0xb4b6a9,0x30342a]){
  const colour=new T.Color(hex);let maxGap=0,count=0;
  for(let i=0;i<p.count;i++)if(a.getX(i)===0&&Math.max(Math.abs(c.getX(i)-colour.r),Math.abs(c.getY(i)-colour.g),Math.abs(c.getZ(i)-colour.b))<1e-6){
   count++;point.fromBufferAttribute(p,i);let gap=Infinity;for(const t of host){t.closestPointToPoint(point,closest);gap=Math.min(gap,point.distanceTo(closest));}maxGap=Math.max(maxGap,gap);
  }
  assert.ok(count>=3&&maxGap<.0025,`${lod}/${pose}: sewn patch${hex} follows the coat, gap${maxGap}`);gaps.push(maxGap);
 }
 console.log('PASS baked float-coat fit',JSON.stringify({lod,pose,gaps}));
}
