#!/usr/bin/env node
// Read committed JSON, reconstruct calls from its input, and run cases in a
// different order. This does not invoke exporters or rewrite golden files.
import fs from 'node:fs';
import path from 'node:path';
import {gunzipSync} from 'node:zlib';
import {execFileSync,spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {root,plain,clone,mulberry32,nanAsNull,assertParity} from './common.mjs';

const argument=name=>{const i=process.argv.indexOf(name);return i<0?null:process.argv[i+1];};
const selected=argument('--module'),order=argument('--order')||'reverse';
assert(['forward','reverse','shuffle'].includes(order),'unknown case order');
const files=['infantry','radio'].flatMap(domain=>fs.readdirSync(path.join(root,'native/golden',domain)).sort().map(name=>({domain,name,module:domain+'/'+name.split('.')[0]})));
if(!selected){
  const results=[];
  for(const item of files){
    const r=spawnSync(process.execPath,[import.meta.filename,'--module',item.module,'--order',order],{cwd:root,encoding:'utf8',maxBuffer:4*1024*1024});
    assert(r.stdout,`${item.module}: no report: ${r.stderr}`);
    const report=JSON.parse(r.stdout);results.push(report);
    console.log(`${r.status===0?'PASS':'FAIL'} ${item.module}: ${report.replayed} pure cases, ${report.stepped} stepped cases handled by exporter restore checks`);
    for(const e of report.errors)console.log('  '+e.name+': '+e.error);
  }
  const report={schema:1,source_commit:execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8'}).trim(),order,results,
    totals:{suites:results.length,replayed:results.reduce((n,r)=>n+r.replayed,0),stepped:results.reduce((n,r)=>n+r.stepped,0),failures:results.reduce((n,r)=>n+r.errors.length,0)}};
  fs.writeFileSync(path.join(root,`tools/golden/infantry/evidence/pure-replay-${order}.json`),JSON.stringify(report,null,2)+'\n');
  console.log(JSON.stringify(report.totals));process.exitCode=report.totals.failures?1:0;
}else{
  const item=files.find(f=>f.module===selected);assert(item,`unknown module ${selected}`);
  const bytes=fs.readFileSync(path.join(root,'native/golden',item.domain,item.name));
  const golden=JSON.parse(item.name.endsWith('.gz')?gunzipSync(bytes):bytes);
  execFileSync('git',['diff','--exit-code',golden.js_commit,'--','game/js','game/vendor'],{cwd:root,stdio:'pipe'});
  // One game module per process keeps inventory's catalogue extension separate
  // from the item-only module, as it is in the actual exporters.
  let library,math,pose,view,handrig;
  if(['infantry/skeleton','infantry/grips','infantry/handfits'].includes(selected)){
    math=await import('./three.mjs');pose=await import('./pose-state.mjs');
    if(selected==='infantry/skeleton')library=pose.P;
    if(selected==='infantry/grips')library={...await import('../../../../game/js/units/infantry/handkit.js'),...await import('../../../../game/js/units/infantry/handposes.js')};
    handrig=await import('../../../../game/js/units/infantry/handrig.js');
    if(selected==='infantry/handfits')view=await import('../../../../game/js/units/infantry/viewmodel.js');
  }else if(!['infantry/rifleman','radio/commandnet'].includes(selected)){
    library=await import(new URL('../../../../game/js/'+(item.domain==='infantry'?'units/infantry/':'voice/')+selected.split('/')[1]+'.js',import.meta.url));
  }
  Math.random=mulberry32(golden.seed);
  function transformInto(b,s){
    b.position.fromArray(s.position);b.scale.fromArray(s.scale);b.visible=s.visible;
    [b.rotation._x,b.rotation._y,b.rotation._z,b.rotation._order]=s.rotation;
    [b.quaternion._x,b.quaternion._y,b.quaternion._z,b.quaternion._w]=s.quaternion;
  }
  function handSurfaces(sk){
    const T=math.T;sk.root.updateMatrixWorld(true);
    return sk.person.meshes.map(m=>({lod:m.geometry.userData.lod,hands:Object.fromEntries(['L','R'].map(side=>{
      const si=m.geometry.attributes.skinIndex,sw=m.geometry.attributes.skinWeight,bi=pose.P.BONES.findIndex(b=>b[0]==='hand'+side),points=[];
      for(let i=0;i<si.count;i++){let weight=0;for(let k=0;k<4;k++)if(si.getComponent(i,k)===bi)weight+=sw.getComponent(i,k);if(weight>.99)points.push(sk.weaponModel.group.worldToLocal(m.localToWorld(m.getVertexPosition(i,new T.Vector3()))).toArray());}
      return[side,points];
    }))}));
  }
  async function replay(c){
    const input=clone(c.input),args=input.args||[],fn=input.fn;
    if(selected==='infantry/ballistics'){
      if(!fn){const p=input.projectile,rng=mulberry32(input.rng),result=library.impact(p,...input.normal,input.material,input.thickness,rng);return{result,projectile:p,rng:rng.state()};}
      if(fn==='mulberry32'||fn==='rngSeeded'){const rng=fn==='mulberry32'?mulberry32(args[0]):library.rngSeeded(args[0]);return Array.from({length:args[1]},()=>rng());}
      if(fn==='groundRange'){const info={},range=library.groundRange(...args,{info});return{range,info};}
    }
    if(selected==='infantry/medical'){
      if(fn==='normaliseHit'){const rng=mulberry32(input.rng),hit=library.normaliseHit(args[0],rng);return{hit,rng:rng.state()};}
      if(fn==='fragmentHits'){const rng=mulberry32(input.rng),hits=library.fragmentHits(args[0],args[1],rng,args[2]);return{hits,rng:rng.state()};}
    }
    if(selected==='infantry/animation'){
      if(fn==='stepSpring'){const state=input.state;library.stepSpring(state,'p','v',input.target,input.omega,input.damping,input.dt);assert(Number.isNaN(state.p)&&Number.isNaN(state.v),'carried defect must actually return NaN');return{numeric:nanAsNull([state.p,state.v]),numeric_fields:['p','v'],nan_fields:[true,true]};}
    }
    if(selected==='infantry/sdfmesh'){
      if(fn==='SdfKit.mesh'){const kit=new library.SdfKit();kit.prims=args[0].primitives;return kit.mesh(args[1]);}
      if(fn==='chainWeights')return library.chainWeights(...args,{});
      if(fn==='top4'){const indices=[],weights=[];library.top4(...args,indices,weights,0);return{indices,weights};}
    }
    if(selected==='infantry/sdfsimplify'&&fn==='cutSurface'){
      assert.equal(args[1].predicate,'y>0');return library.cutSurface(args[0],(x,y,z)=>y>0);
    }
    if(selected==='radio/operations'){
      assert.equal(fn,'targets');const {setup}=await import('../../radio/_support/operations-fixture.mjs'),m=setup(args[0]||{});
      return m.net.targets().map(t=>({...plain(t,['identity']),status:t.status(),orders:t.orders.map(o=>({...plain(o),validation:o.validate()}))}));
    }
    if(selected==='infantry/skeleton'&&fn==='createSkeleton')return pose.poseAdapter.read(library.createSkeleton());
    if(selected==='infantry/grips'){
      if(fn==='handSocket'){const socket=library.handSocket(...args);return socket?{...socket,rotation:socket.rotation.toArray()}:null;}
      if(fn==='buildMarine+poseSkeleton'){
        const sk=pose.P.buildMarine(input.options);sk.root.position.fromArray(input.root.position);sk.root.rotation.y=input.root.yaw;pose.P.poseSkeleton(sk,pose.P.makePose(input.pose),input.dt);
        return{rig:pose.poseAdapter.read(sk),anchors:plain(sk.weaponModel.anchors),surfaces:handSurfaces(sk)};
      }
      if(fn==='buildHand+pose'){
        const hand=handrig.buildHand(args[0]),d=hand.userData,meshes=[];d.pose(args[1],args[2]);hand.updateMatrixWorld(true);
        hand.traverse(m=>{if(m.isSkinnedMesh){m.skeleton.update();const points=[];for(let i=0;i<m.geometry.attributes.position.count;i++)points.push(m.getVertexPosition(i,new math.T.Vector3()).toArray());meshes.push({points,bind:m.bindMatrix.toArray(),bones:m.skeleton.bones.map(pose.transform)});}});
        return{wrist:d.wrist?.toArray()||null,meshes};
      }
    }
    if(selected==='infantry/handfits'){
      if(fn==='sdfHandGeo'){const s=view.sdfHandGeo(args[0]);return{w:plain(s.w),tris:s.tris??s.g.index.count/3,attributes:Object.fromEntries(Object.entries(s.g.attributes).map(([k,a])=>[k,plain(a.array)])),index:plain(s.g.index.array)};}
      if(fn==='createViewmodel.update'){
        assert.equal(input.rng,'constant 0.5');const {createRifleman}=await import('../../../../game/js/units/infantry/rifleman.js'),r=createRifleman({loadout:input.loadout,seed:input.seed,rng:()=>.5}),vm=view.createViewmodel();
        r.slot=input.slot;r.glMode=input.gl;r.soldier.ads=input.ads;vm.update(input.dt,r);vm.root.updateMatrixWorld(true);
        return{arms:Object.fromEntries(Object.entries(vm.arms).map(([side,a])=>[side,{upper:pose.transform(a.up),forearm:pose.transform(a.fo),hand:pose.transform(a.hand),wrist:a.hand.userData.wrist.toArray()}]))};
      }
      if(fn==='attachFittedHandPose'){
        const hand=new math.T.Group(),d=hand.userData;d.activeProfile={shapes:{grip:{morphTargetInfluences:[0,0,0]}},wrist:new math.T.Vector3().fromArray(args[0].profileWrist)};d.rail={wrist:new math.T.Vector3().fromArray(args[0].railWrist)};
        const rig=handrig.attachFittedHandPose(hand);rig.setPose(args[1],args[2]);rig.setRail(args[3]);return{weights:[...d.activeProfile.shapes.grip.morphTargetInfluences],wrist:d.wrist.toArray()};
      }
      if(fn==='solveArm'){
        const s=input.state,arm={up:new math.T.Object3D(),fo:new math.T.Object3D(),hand:new math.T.Object3D(),sh:new math.T.Vector3().fromArray(s.shoulder),pole:new math.T.Vector3().fromArray(s.pole),side:input.side};
        transformInto(arm.up,s.upper);transformInto(arm.fo,s.forearm);transformInto(arm.hand,s.hand);arm.hand.userData.wrist=new math.T.Vector3().fromArray(s.wrist);view.solveArm(arm,new math.T.Vector3(...input.target),input.constrainHand);
        return{upper:pose.transform(arm.up),forearm:pose.transform(arm.fo),hand:pose.transform(arm.hand)};
      }
      throw Error('unrecognized hand-fit operation '+fn);
    }
    assert(fn,`missing function selector for ${c.name}`);
    const keys=fn.split('.'),owner=keys.slice(0,-1).reduce((o,k)=>o[k],library),value=owner[keys.at(-1)];
    assert(value!==undefined,`unknown export ${fn}`);return typeof value==='function'?value.apply(owner,args):value;
  }
  let cases=golden.cases.filter(c=>!c.steps),stepped=golden.cases.length-cases.length;
  if(order==='reverse')cases.reverse();
  if(order==='shuffle'){const rng=mulberry32(740321);for(let i=cases.length-1;i>0;i--){const j=Math.floor(rng()*(i+1));[cases[i],cases[j]]=[cases[j],cases[i]];}}
  const errors=[];
  const canonical=v=>Array.isArray(v)?v.map(canonical):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])):v;
  for(const c of cases){try{const actual=await replay(c);assertParity(canonical(plain(actual===undefined?null:actual)),canonical(c.output),selected+'/'+c.name);}catch(error){errors.push({name:c.name,error:error.message.slice(0,1500)});}}
  console.log(JSON.stringify({module:selected,js_commit:golden.js_commit,order,replayed:cases.length,stepped,errors}));process.exitCode=errors.length?1:0;
}
