// Actual Marine self-aid: renders the reach failure found during visual review.
export default { name: 'infantry-reach', seed: 1980, query: '?debug&auto&kb&peace&res=0.45', run: async h => {
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > .9", 30000);
  await h.key('tap', 'KeyY');
  await h.waitFor('__G.G.craft === "foot" && __G.marine.vm.root.visible', 15000);
  const joined = `Object.values(__G.marine.vm.arms).every(a => {
    const T=__G.THREE, tip=new T.Vector3(0,-.28,0).applyQuaternion(a.fo.quaternion).add(a.fo.position);
    const wrist=a.hand.userData.wrist.clone().applyQuaternion(a.hand.quaternion).add(a.hand.position);
    return tip.distanceTo(wrist)<1e-5;
  })`;
  await h.expect(joined, 'Production rifle wrists connect to the forearms without changing grip anchors');
  await h.eval(`(() => {
    // A known dressing wound: ballistic hit() deliberately has a no-bleed RNG
    // outcome, so it cannot be the precondition of a treatment-pose test.
    const m=__G.marine; m.M.damage('legL',26);
    m.M.bleeds.push({id:m.M.nextId++,region:'legL',zone:'shin',type:'light',rate:16,ctl:'tq',name:'TEST WOUND',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false});
    m.aim(m.S.yaw,-.75); m.key('KeyK');
    return {action:m.M.action,bleeds:m.M.bleeds,ui:m.ui};
  })()`);
  // Observe the finite treatment in-page: slow IPC polling/screenshot readback can
  // miss the complete action on a loaded software renderer. Freeze only once the
  // production overlay actually reaches its endpoint; never extend treatment.
  await h.eval(`new Promise(resolve=>{
    const m=__G.marine,t0=__G.war.time;
    const tick=()=>{
      if(m.M.action?.by.self && m.BV.mode==='aid' && m.BV.k>.99){
        window.__reachResumeState=__G.G.state;__G.G.state='paused';
        resolve({ready:true,action:m.M.action,mode:m.BV.mode,k:m.BV.k});
      }else if(__G.war.time-t0>15){resolve({ready:false,action:m.M.action,mode:m.BV.mode,k:m.BV.k});}
      else requestAnimationFrame(tick);
    };requestAnimationFrame(tick);
  })`,'Observe real treatment and retain its rendered endpoint for inspection');
  await h.expect('__G.marine.M.action?.by.self && __G.marine.BV.mode === "aid" && __G.marine.BV.k > .99','Production self-aid reaches its connected overlay while treatment is active');
  await h.expect(joined, 'Self-aid keeps both wrists connected at an otherwise unreachable target');
  await h.shot('self-aid-connected-wrists');
  await h.expect('__G.marine.M.action?.by.self', 'Reach correction preserves the production medical action');
} };
