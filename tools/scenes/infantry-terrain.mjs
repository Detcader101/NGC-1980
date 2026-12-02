// Controlled production-skeleton inspection, not a collision/vault or mission benchmark.
// Reusable unchanged on the parent: it records the old root-plane penetration as a retained failure.
import {fileURLToPath} from 'node:url';
import {createTerrainProbe} from '../infantryterrainmeasure.mjs';
export default {name:'infantry-terrain',seed:1980,query:'dev/infantry.html?view=model&debug&ui=0&res=1&seed=1980',fixtureFiles:[fileURLToPath(new URL('../infantryterrainmeasure.mjs',import.meta.url))],async run(h){
  await h.waitFor('window.__I?.marines',30000);
  await h.eval(`(async()=>{
    const I=__I,T=I.THREE,{makePose,poseSkeleton}=await import('../js/units/infantry/soldiermodel.js'),{createSoldier}=await import('../js/units/infantry/soldier.js');
    I.marines.forEach(m=>m.root.visible=false);I.models.forEach(m=>m.group.visible=false);
    I.scene.children.filter(o=>o.isMesh).forEach(o=>o.visible=false);
    const me=I.marines[0];me.root.visible=true;me.root.position.set(0,0,0);
    const mat=new T.MeshLambertMaterial({color:0x756c55,side:T.DoubleSide});
    const terrain=new T.Mesh(new T.PlaneGeometry(6,6,60,60).rotateX(-Math.PI/2),mat);I.scene.add(terrain);
    const state=window.__terrain={me,kind:'slope',stance:'stand',time:0,playing:false,traces:[],phase:0,S:createSoldier({rng:()=>.5,swayScale:0}),ground:(x,z)=>x*.35};
    const lowProbe=(${createTerrainProbe.toString()})(T,me);
    I.cam.t.set(0,.9,0);I.cam.yaw=-2.4;I.cam.pitch=.14;I.cam.dist=4.3;
    const point=new T.Vector3();
    state.read=()=>{
      me.root.updateMatrixWorld(true);const out={kind:state.kind,minGap:Infinity,finite:true,stance:state.S.stance,stanceT:state.S.stanceT,contacts:me.state.footContacts?.map(c=>({...c}))||null,ankles:[]};
      for(const sd of ['L','R']){const foot=me.bones['foot'+sd];foot.getWorldPosition(point);out.ankles.push([point.x,point.y,point.z]);
        for(const x of [-.054,.054])for(const z of [-.189,.069]){point.set(x,-.071,z);foot.localToWorld(point);out.minGap=Math.min(out.minGap,point.y-state.ground(point.x,point.z));}
      }out.finite=Object.values(me.bones).every(b=>b.matrixWorld.elements.every(Number.isFinite));out.low=lowProbe(state.ground,state.playing?state.S.stance:state.stance);return out;
    };
    state.pose=()=>{const phase=state.phase,stance=phase<1?'stand':phase<2?'prone':'stand',p=makePose({stance:state.stance,stanceFrom:state.stance,stanceTo:state.stance});
      if(state.kind==='stance'){const t=phase<1?phase:phase<2?phase-1:phase-2;p.stance=stance;p.stanceFrom=phase<1?'stand':phase<2?'stand':'prone';p.stanceTo=phase<1?'stand':phase<2?'prone':'stand';p.stanceT=phase<1?1:Math.min(1,t/.8);}
      poseSkeleton(me,state.playing?state.S.pose():p,1/60,state.ground);I.render();};
    state.set=(kind,stance='stand')=>{state.kind=kind;state.stance=stance;state.phase=0;state.playing=false;me.root.position.set(0,0,0);me.root.rotation.set(0,0,0);
      state.ground=kind==='slope'?(x,z)=>x*.35:kind==='bound'?(x,z)=>x*.75:kind==='step'?(x,z)=>x>0?.18:0:()=>0;
      const p=terrain.geometry.attributes.position;for(let i=0;i<p.count;i++)p.setY(i,state.ground(p.getX(i),p.getZ(i)));p.needsUpdate=true;terrain.geometry.computeVertexNormals();
      I.cam.t.set(0,.9,0);I.cam.yaw=-2.4;I.cam.pitch=.14;I.cam.dist=4.3;state.pose();return state.read();};
    const tick=()=>{if(state.playing){const end=Math.min(7,(performance.now()-state.started)/1000);while(state.phase<end){const dt=Math.min(1/120,end-state.phase);const want=state.phase<.6?'stand':state.phase<3.5?'prone':'stand',input=state.lastStance===want?{}:{stance:want};state.lastStance=want;state.S.step(dt,input,{groundY:state.ground});state.phase+=dt;}state.pose();state.traces.push(state.read());if(state.phase>=7)state.playing=false;}requestAnimationFrame(tick);};requestAnimationFrame(tick);
    state.set('slope');return state.read();
  })()`);
  for(const kind of ['slope','step']){
    await h.eval(`__terrain.set('${kind}')`);
    await h.expect('__terrain.read().finite','Terrain fitting preserves finite production bone transforms: '+kind);
    await h.expect('__terrain.read().minGap>-.002','Every sampled sole corner clears its surface: '+kind);
    await h.eval('__terrain.read()','Actual sole/ground contact trace');
    await h.shot(kind+'-foot-contact');
    await h.eval('(__I.cam.t.set(0,.2,0),__I.cam.dist=1.8,__I.render())');
    await h.shot(kind+'-sole-closeup');
  }
  for(const stance of ['crouch','prone'])for(const kind of ['slope','bound','step']){
    await h.eval(`(__terrain.set('${kind}','${stance}'),__I.cam.t.set(0,.6,.5),__I.cam.dist=4.2,__I.render())`);
    await h.expect('__terrain.read().finite',`${stance} ${kind}: finite production rig`);
    await h.expect('__terrain.read().low.minGap>=-.002',`${stance} ${kind}: knee/shin/sole or elbow/hip/knee/boot surfaces clear terrain`);
    await h.expect('__terrain.read().low.fit?.active&&__terrain.read().low.fit.maxCorrection<=.320001',`${stance} ${kind}: bounded low-stance contact fit is active`);
    await h.eval('__terrain.read().low',`${stance} ${kind} contact measurements`);await h.shot(`${stance}-${kind}-body`);
    await h.eval('(__I.cam.t.set(0,.2,.65),__I.cam.dist=2.5,__I.render())');await h.shot(`${stance}-${kind}-contacts`);
  }
  await h.eval("(__terrain.set('stance'),__terrain.phase=1.95,__terrain.pose(),__terrain.read())");
  await h.shot('prone-retained');
  await h.eval("(__terrain.phase=2.95,__terrain.pose(),__terrain.read())");
  await h.expect('__terrain.read().finite','Stand/prone/stand target poses remain finite');
  await h.shot('standing-return');
  if(h.capture){await h.clip('stand-prone-stand-production-timing',{durationMs:8500},async()=>{await h.eval("(__terrain.set('stance'),__terrain.S.place(0,0,0,0),__terrain.lastStance=null,__terrain.started=performance.now(),__terrain.playing=true)");});await h.eval('({frames:__terrain.traces.length,first:__terrain.traces[0],last:__terrain.traces.at(-1),sawProne:__terrain.traces.some(t=>t.stance===\"prone\"&&t.stanceT===1),trace:__terrain.traces})','Rendered-frame production soldier stance trace; controlled model preview');await h.expect('__terrain.S.stance===\"stand\"&&__terrain.S.stanceT===1&&__terrain.traces.some(t=>t.stance===\"prone\"&&t.stanceT===1)','Recorded production stance cycle reaches prone and returns to stand');}
  await h.goto('dev/infantry.html?debug&fixed&ui=0&res=1&seed=1980');
  await h.waitFor('window.__I?.S',30000);
  await h.eval('(__I.third=true,__I.scope=false,__I.teleport(60,-120,Math.PI/2),__I.advance(.4),__I.me.state.footContacts)');
  await h.expect('__I.S.onGround&&__I.me.state.footContacts?.some(c=>c.active&&c.fitted)','Production range connects the actual hill sampler to the player skeleton');
  await h.shot('range-hill-third-person');
  await h.notblank();
}};
