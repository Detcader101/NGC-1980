import './_support/view-host-state.mjs';
import {T} from './_support/three.mjs';
import {transform} from './_support/pose-state.mjs';
import {digest as geometry} from '../geo/_support/digest.mjs';
import {exportGolden,pure,mulberry32} from './_support/common.mjs';
const {createViewmodel}=await import('../../../game/js/units/infantry/viewmodel.js');
const {createBodyVM}=await import('../../../game/js/units/infantry/bodyvm.js');
const {createThrowVM}=await import('../../../game/js/units/infantry/throwvm.js');
await exportGolden('infantry/viewhost-effects',()=>{
 const rng=mulberry32(19801110),previous=Math.random;let calls=0;Math.random=()=>{calls++;return rng();};const cases=[];
 try{for(let i=0;i<2;i++){
  const vm=createViewmodel(),flash=vm.__nativeHost().flash;
  if(i===0)cases.push(pure('flash planes and material','flash',[],{group:transform(flash),meshes:flash.children.map(m=>({transform:transform(m),geometry:geometry(m.geometry),material:{type:m.material.type,color:m.material.color.toArray(),transparent:m.material.transparent,opacity:m.material.opacity,blending:m.material.blending,depthWrite:m.material.depthWrite,side:m.material.side}}))}));
  let before=calls;createBodyVM(vm);cases.push(pure(`body/${i}`,'body',[],{draws:calls-before,cursor:rng.state()}));before=calls;createThrowVM(vm);cases.push(pure(`throw/${i}`,'throw',[],{draws:calls-before,cursor:rng.state()}));const lines=[[50,.01],[100,.03],[250,.09],[300,.13]];vm.lawLines=lines;before=calls;vm.setWeapon('M72A2',false);cases.push(pure(`law/${i}`,'law',[lines],{draws:calls-before,cursor:rng.state(),geometry:geometry(vm.model.parts.reticle.children[0].geometry)}));
 }}finally{Math.random=previous;}
 return cases;
});
