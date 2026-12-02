// Live camera diagnostic, reusable unchanged on the integration parent.
// Wait for rendered frames after view changes; retain observations even on failure.
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 30000);
  await h.key('tap', 'KeyY');
  await h.waitFor("__G.G.craft==='foot' && __G.foot.exists", 10000);
  await h.eval(`(() => {
    const m=__G.marine, original=m.vm.render;
    window.__hostView={draws:0,frames:0,observations:[]};
    m.vm.render=function(...args){__hostView.draws++;return original.apply(this,args);};
    window.__viewFrames=()=>{__hostView.frames=0;const step=()=>{if(++__hostView.frames<5)requestAnimationFrame(step);};requestAnimationFrame(step);};
    window.__viewRead=()=>{const c=__G.zCam.position,e=m.S.eye;return {view:m.view,firstPerson:m.firstPerson(),hostFirstPerson:__G.foot.firstPerson(),distance:Math.hypot(c.x-e.x,c.y-e.y,c.z-e.z),draws:__hostView.draws,frames:__hostView.frames,overlayWeight:__G.rkPost?.uniforms.uOver.value};};
    m.aim(m.S.yaw+2.2,-0.05);__viewFrames();return 1;
  })()`);
  await h.waitFor('__hostView.frames>=5', 30000);
  await h.eval('(__hostView.observations.push(__viewRead()),__viewRead())');
  await h.shot('live-first-person');
  await h.eval("(__G.marine.view='third',__viewFrames(),1)");
  await h.waitFor('__hostView.frames>=5', 30000);
  await h.eval('(__hostView.observations.push(__viewRead()),window.__viewDraws=__hostView.draws,__viewFrames(),__viewRead())');
  await h.waitFor('__hostView.frames>=5', 30000);
  await h.eval('(__hostView.observations.push(__viewRead()),__hostView.observations)');
  await h.expect("!__G.marine.firstPerson() && !__G.foot.firstPerson() && __viewRead().distance>1", 'Live third-person camera remains behind the body after rendered frames');
  await h.expect('__hostView.draws===__viewDraws', 'First-person overlay stops drawing in third person');
  await h.shot('live-third-person');
  await h.key('tap','KeyV');
  await h.eval('(__viewFrames(),1)');
  await h.waitFor('__hostView.frames>=5',30000);
  await h.expect('__G.marine.firstPerson() && __viewRead().distance<0.2 && __hostView.draws>__viewDraws', 'V restores the eye camera and weapon overlay');
  await h.shot('live-return-first-person');
}
