import './_support/three.mjs';
import {exportGolden,plain} from './_support/common.mjs';
import {digest} from '../geo/_support/digest.mjs';
import {transform} from './_support/pose-state.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {createRifleman}=await import('../../../game/js/units/infantry/rifleman.js');
await exportGolden('infantry/fp-model',()=>[[0,false],[0,true],[1,false],[2,false],[3,false]].map(([slot,gl])=>{
 const r=createRifleman({loadout:'range',seed:1980,rng:()=>.5}),vm=createViewmodel();r.slot=slot;r.glMode=gl;r.soldier.ads=1;vm.update(0,r);vm.root.updateMatrixWorld(true);
 const objects=[];
 for(const side of ['L','R'])for(const part of ['up','fo','hand']){
  // This fixture covers the fitted arm/hand subsystem; hand-held magazines/rounds belong to the stepped VM port.
  const list=[];vm.arms[side][part].traverse(o=>{if(part!=='hand'||o===vm.arms[side].hand||o.name==='hand'+side)list.push(o);});
  objects.push({side,part,objects:list.map(o=>({name:o.name,parent:o.parent?list.indexOf(o.parent):-1,transform:transform(o),...(o.isMesh?{geometry:digest(o.geometry),morph:Object.fromEntries(Object.entries(o.geometry.morphAttributes).map(([k,v])=>[k,v.map(a=>plain(a.array))])),relative:o.geometry.morphTargetsRelative,weights:plain(o.morphTargetInfluences||[]),material:{name:o.material.name,side:o.material.side,roughness:o.material.roughness,metalness:o.material.metalness,vertexColors:o.material.vertexColors,patch:o.material.customProgramCacheKey(),lpSeed:o.material.userData.lp.lpSeed.value.toArray(),lpSkin:o.material.userData.lp.lpSkin.value.toArray()}}:{})}))});
 }
 return {name:`${slot}/${gl}`,input:{slot,gl},output:objects};
}));
