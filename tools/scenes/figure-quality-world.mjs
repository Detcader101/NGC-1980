// Main-game lighting/post and production instanced deck crew, plus a staged five-man near-rig inspection.
// INFANTRY_PART=deck keeps the imported integration fixture to its actual deck-crew checks.
const integration=(await import('./infantry-integration.mjs')).default;
export default {name:'figure-quality-world',seed:1980,query:'?debug&auto&peace&rk=all&res=.7&seed=1980',run:async h=>{
 await integration.run(h);
 await h.eval(`(()=>{const G=__G,D=__deck,c=G.war.carrier,m=D.members.find(p=>p.jersey==='yellow')||D.members[0],w=G.GR.toWorld(c,m.x,m.z),p=G.GR.toWorld(c,m.x+28.284,m.z-28.284),y=c.p.y+(m.y??8);D.camera.position.set(p.x,y+3,p.z);D.camera.lookAt(w.x,y+1,w.z);D.camera.fov=50;D.camera.updateProjectionMatrix();D.camera.updateMatrixWorld(true);return true;})()`);
 await h.wait(300);await h.expect('__deck.info().finite && __deck.info().draws>0','40 m production deck crowd remains instanced and finite');await h.shot('deck-crowd-40m');
 await h.eval(`(async()=>{
  const G=__G,T=G.THREE,D=__deck,C=G.war.carrier,{buildMarine,poseSkeleton,makePose}=await import('./js/units/infantry/soldiermodel.js');
  const scene=G.war.ground.root.parent,models=[];const y=C.p.y+8;
  for(let seed=0;seed<5;seed++){
   const sk=buildMarine({seed,detail:'low',pack:false}),p=G.GR.toWorld(C,-5+seed*.75,20);sk.root.position.set(p.x,y,p.z);sk.root.rotation.y=C.yaw;scene.add(sk.root);poseSkeleton(sk,makePose({breath:Math.sin(seed),gait:'idle'}),2.7);models.push(sk);
  }
  const state=window.__figures={models,camera:D.camera,C,y,view:(near)=>{
   const centre=G.GR.toWorld(C,-3.5,20),p=G.GR.toWorld(C,near?-3.3:-3.5,near?18.5:14);
   D.camera.position.set(p.x,y+(near?1.6:1.3),p.z);D.camera.lookAt(centre.x,y+(near?1.57:1.0),centre.z);D.camera.fov=near?70:50;D.camera.updateProjectionMatrix();D.camera.updateMatrixWorld(true);
   G.zCam.position.copy(D.camera.position);G.zCam.updateMatrixWorld(true);return true;
  }};state.view(false);return models.map(sk=>({seed:sk.person.seed,chestY:sk.bones.chest.position.y,triangles:sk.person.tris}));
 })()`,'Staged production near rigs in actual main-game scene; simulation paused, inspection camera');
 await h.wait(300);await h.shot('squad-stature-main-lighting');
 await h.eval('__figures.view(true)');await h.wait(300);await h.shot('squadmate-1m5-main-lighting');
 await h.notblank();
}};
