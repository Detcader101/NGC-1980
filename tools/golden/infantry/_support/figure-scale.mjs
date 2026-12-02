// Actual source geometry/posed rig measurements, metres. No source module or fixture is changed.
import {T} from './three.mjs';
import fs from 'node:fs';
const S=await import('../../../../game/js/units/infantry/soldiermodel.js');
const H=await import('../../../../game/js/units/infantry/humanfig.js');
const F=await import('../../../../game/js/units/air/rotary/figures.js');
const C=await import('../../../../game/js/interiors/crewfig.js');
const rows=[],point=new T.Vector3();
function measure(meshes,bandY=null){const min=[Infinity,Infinity,Infinity],max=[-Infinity,-Infinity,-Infinity];let bandMin=Infinity,bandMax=-Infinity,n=0;for(const mesh of meshes){for(let i=0;i<mesh.geometry.attributes.position.count;i++){mesh.getVertexPosition(i,point).applyMatrix4(mesh.matrixWorld);const v=point.toArray();for(let k=0;k<3;k++){min[k]=Math.min(min[k],v[k]);max[k]=Math.max(max[k],v[k]);}if(bandY!==null&&Math.abs(point.y-bandY)<.045){bandMin=Math.min(bandMin,point.x);bandMax=Math.max(bandMax,point.x);}n++;}}return{min,max,size:max.map((x,i)=>x-min[i]),vertices:n,...(Number.isFinite(bandMin)?{shoulderBandWidth:bandMax-bandMin}:{})};}
function allMeshes(root){root.updateMatrixWorld(true);const out=[];root.traverseVisible(o=>{if(o.isMesh)out.push(o);});return out;}
const geom=g=>{const mesh=new T.Mesh(g);mesh.updateMatrixWorld(true);return measure([mesh]);};
function rig(pose,pelvis){const sk=S.createSkeleton();for(const [name,rot]of Object.entries(pose))sk.bones[name].rotation.set(...rot,'XYZ');if(pelvis)sk.bones.pelvis.position.fromArray(pelvis);sk.root.updateMatrixWorld(true);return sk;}
function rigMetrics(sk){const eye=sk.bones.head.localToWorld(new T.Vector3(...S.EYE_LOCAL));const l=sk.bones.upperArmL.getWorldPosition(new T.Vector3()),r=sk.bones.upperArmR.getWorldPosition(new T.Vector3());return{eye:eye.toArray(),shoulderJointSpan:l.distanceTo(r),shoulderBandY:(l.y+r.y)/2};}
function add(row){rows.push(row);console.log(JSON.stringify(row));}
for(const detail of ['high','low'])for(const seed of [1,2,4]){
 const sk=S.buildMarine({seed,detail,weapon:'M16A1'});
 for(const stance of ['stand','crouch','prone']){const p=S.makePose({stance});for(let i=0;i<120;i++)S.poseSkeleton(sk,p,1/60,()=>0);sk.root.updateMatrixWorld(true);const refs=rigMetrics(sk);
 for(const mesh of sk.person.meshes)add({kind:'soldier',detail,seed,lod:mesh.geometry.userData.lod,stance,...refs,bounds:measure([mesh],refs.shoulderBandY)});
 if(stance==='stand'){const group=sk.weaponModel.group,inv=group.matrixWorld.clone().invert(),meshes=[];group.traverse(o=>{if(o.isMesh)meshes.push(o);});const min=[Infinity,Infinity,Infinity],max=[-Infinity,-Infinity,-Infinity];for(const mesh of meshes)for(let i=0;i<mesh.geometry.attributes.position.count;i++){mesh.getVertexPosition(i,point).applyMatrix4(mesh.matrixWorld).applyMatrix4(inv);const a=point.toArray();for(let k=0;k<3;k++){min[k]=Math.min(min[k],a[k]);max[k]=Math.max(max[k],a[k]);}}add({kind:'M16A1',detail,seed,localBounds:{min,max,size:max.map((v,i)=>v-min[i])},buttToMuzzle:new T.Vector3(...sk.weaponModel.anchors.butt).distanceTo(new T.Vector3(...sk.weaponModel.anchors.muzzle))});}
 }
}
for(const scale of [1,.97]){const f=F.buildMarine({variant:0,scale});for(const stance of ['stand','kneel','prone','seated']){f.pose(stance,0);f.group.updateMatrixWorld(true);const eye=stance==='seated'?f.group.getObjectByName('head').localToWorld(new T.Vector3(...S.EYE_LOCAL)):new T.Vector3(0,1.66,-.095).applyMatrix4(f.group.children[0].matrixWorld);add({kind:'lite-marine',scale,stance,eyeReference:eye.toArray(),shoulderJointSpan:.38*scale,bounds:measure(allMeshes(f.group))});}}
const crowd=F.buildMarine({variant:0,scale:1}),riflePoints=[];crowd.group.traverse(o=>{if(!o.isMesh||!o.geometry.attributes.aRM)return;const rm=o.geometry.attributes.aRM,p=o.geometry.attributes.position;for(let i=0;i<p.count;i++)if(rm.getX(i)===.5&&rm.getY(i)===.5)riflePoints.push(p.getX(i),p.getY(i),p.getZ(i));});add({kind:'crowd-M16A1',bounds:geom(new T.BufferGeometry().setAttribute('position',new T.Float32BufferAttribute(riflePoints,3))),selection:'source rifle aRM=0.5,0.5'});
for(const kind of ['deck','sailor','officer','pilot','jetPilot','heloPilot','tanker','marine','civil'])for(const stance of ['stand','kneel','seated']){
 const arms=kind==='marine'&&stance==='seated'?'rifle':['pilot','jetPilot','heloPilot'].includes(kind)?'controls':kind==='tanker'?'wheel':'side',cp=H.crewPose(stance,arms,{}),sk=rig(cp.pose,cp.pelvis),refs=rigMetrics(sk);
 if(kind==='marine'&&stance==='seated'){const seated=S.buildMarine({seed:1,detail:'low',variation:false,pack:false,weapon:'M16A1'});S.poseSkeleton(seated,S.makePose({seat:true}),0);seated.root.updateMatrixWorld(true);const actual=rigMetrics(seated);refs.eye=[-actual.eye[0],actual.eye[1]-.45,-actual.eye[2]];}
 add({kind,stance,eyeReference:refs.eye,shoulderJointSpan:refs.shoulderJointSpan,bounds:geom(C.crewGeometry(kind,stance,{seed:1,detail:'crew',arms}))});
}
const vmModule=await import('../../../../game/js/units/infantry/viewmodel.js'),rifle=await import('../../../../game/js/units/infantry/rifleman.js');
const r=rifle.createRifleman({loadout:'range',seed:1980,rng:()=>.5}),vm=vmModule.createViewmodel();vm.update(0,r);vm.root.updateMatrixWorld(true);
for(const side of ['L','R']){const a=vm.arms[side];add({kind:'first-person-arm',side,shoulderCamera:a.sh.toArray(),up:measure(allMeshes(a.up)),forearm:measure(allMeshes(a.fo)),hand:measure(allMeshes(a.hand))});}
const source=fs.readFileSync(new URL('../../../../game/js/units/wheeled/wheeledcraft.js',import.meta.url),'utf8'),start=source.indexOf('  function figure(kind) {'),end=source.indexOf('\n  // ---------------------------------------------------------------- presence',start);
const driver=new Function('THREE','buildMarine','return ('+source.slice(start,end).trim()+');')(T,F.buildMarine),save=Math.random;Math.random=()=>.5;try{const f=driver('civ');add({kind:'civilian-driver-upper-body',bounds:measure(allMeshes(f.group)),eyeReference:null});}finally{Math.random=save;}
fs.writeFileSync(new URL('../evidence/rs4-figure-scale/source.json',import.meta.url),JSON.stringify({units:'metres',jsPose:'source/default',fullRigDeclared:'50th-percentile man 1.75m (soldiermodel.js header)',bodyDeclared:'1.78m,about7.5heads (humanfig.js header)',rows},null,2)+'\n');
