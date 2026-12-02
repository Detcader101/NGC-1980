// FIRST-PERSON OVERLAY (ngc/fp-overlay): on foot, the first-person arms + weapon go into the RenderKit post's overlay target
// (renderkit/gamepost.js overT, composited with uOver). Switching to third person must leave that overlay out of the frame:
// the bug (CHAT.md CDX-20261102-004/005) was the last resolved first-person rifle staying composited over the third-person
// body because the arms pass drew nothing (marine.js Mr.overlay, vmOn false) and the cleared multisampled target was never
// resolved into its texture while uOver stayed 1.
// Counts the real vm.render calls and reads the post's uOver after rendered frames in each view (frame-synchronised, as
// Astra's infantry-hostview.mjs does), then takes the player-view screenshots for the eye.
// FPO_RK0=1 runs the same route on the classic path (?rk=0: no post, the arms pass draws straight onto the canvas) and
// checks the post is absent there instead of its uniform.
const RK0 = process.env.FPO_RK0 === '1';
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45' + (RK0 ? '&rk=0' : ''));
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 30000);
  if (RK0) await h.expect("__G.rkPost === null", 'Classic path (?rk=0): no RenderKit post, the arms pass draws straight onto the canvas');
  else await h.expect("!!__G.rkPost && __G.rkPost.uniforms.uOver !== undefined", 'RenderKit post with its overlay uniform is on (desktop default)');
  const over = v => RK0 ? 'true' : `__G.rkPost.uniforms.uOver.value === ${v}`;
  await h.key('tap', 'KeyY');
  await h.waitFor("__G.G.craft==='foot' && __G.foot.exists", 10000);
  await h.eval(`(() => {
    const m = __G.marine, original = m.vm.render;
    window.__fpo = { draws: 0, frames: 0, obs: [] };
    m.vm.render = function (...args) { __fpo.draws++; return original.apply(this, args); };
    window.__fpoFrames = () => { __fpo.frames = 0; const step = () => { if (++__fpo.frames < 6) requestAnimationFrame(step); }; requestAnimationFrame(step); };
    window.__fpoRead = () => { const c = __G.zCam.position, e = m.S.eye; return { view: m.view, firstPerson: m.firstPerson(), hostFirstPerson: __G.foot.firstPerson(),
      distance: +Math.hypot(c.x - e.x, c.y - e.y, c.z - e.z).toFixed(3), draws: __fpo.draws, frames: __fpo.frames, uOver: __G.rkPost ? __G.rkPost.uniforms.uOver.value : null, renderFrame: __G.renderer.info.render.frame }; };
    m.aim(m.S.yaw + 2.2, -0.05); __fpoFrames(); return 1;
  })()`);
  // 1. first person: the arms pass draws every frame and the composite takes the overlay
  await h.waitFor('__fpo.frames >= 6', 30000);
  await h.eval('(__fpo.obs.push(__fpoRead()), window.__d0 = __fpo.draws, __fpoFrames(), __fpoRead())', 'first person');
  await h.waitFor('__fpo.frames >= 6', 30000);
  await h.eval('(__fpo.obs.push(__fpoRead()), __fpoRead())', 'first person +6 frames');
  await h.expect("__G.marine.firstPerson() && __G.foot.firstPerson() && __fpoRead().distance < 0.2", 'First person: camera at the eye');
  await h.expect('__fpo.draws >= __d0 + 5', 'First person: the arms pass draws each frame');
  await h.expect(over(1), 'First person: the post composites the overlay (uOver 1)');
  await h.shot('first-person');
  // 2. third person: no arms pass draw, and the overlay must be left out of the composite (uOver 0)
  await h.eval("(__G.marine.view = 'third', __fpoFrames(), 1)");
  await h.waitFor('__fpo.frames >= 6', 30000);
  await h.eval('(__fpo.obs.push(__fpoRead()), window.__d1 = __fpo.draws, __fpoFrames(), __fpoRead())', 'third person');
  await h.waitFor('__fpo.frames >= 6', 30000);
  await h.eval('(__fpo.obs.push(__fpoRead()), __fpoRead())', 'third person +6 frames');
  await h.expect("!__G.marine.firstPerson() && !__G.foot.firstPerson() && __fpoRead().distance > 1", 'Third person: camera behind the body after rendered frames');
  await h.expect('__fpo.draws === __d1', 'Third person: the arms pass draws nothing');
  await h.expect(over(0), 'Third person: the post leaves the (undrawn) overlay out of the composite (uOver 0)');
  await h.shot('third-person');
  // 3. and back: V returns to the eye and the overlay comes back
  await h.key('tap', 'KeyV');
  await h.eval('(__fpoFrames(), 1)');
  await h.waitFor('__fpo.frames >= 6', 30000);
  await h.eval('(__fpo.obs.push(__fpoRead()), __fpoRead())', 'back to first person');
  await h.expect('__G.marine.firstPerson() && __fpoRead().distance < 0.2 && __fpo.draws > __d1', 'V restores the eye camera and the arms pass');
  await h.expect(over(1), 'Back in first person: the post composites the overlay again (uOver 1)');
  await h.shot('return-first-person');
  // 4. third person again, by the key this time (the player's route), and the same gate
  await h.key('tap', 'KeyV');
  await h.eval('(__fpoFrames(), 1)');
  await h.waitFor('__fpo.frames >= 6', 30000);
  await h.eval('(__fpo.obs.push(__fpoRead()), __fpo.obs)', 'third person by V');
  await h.expect('!__G.marine.firstPerson() && ' + over(0), 'V to third person: overlay out of the composite');
  await h.shot('third-person-by-key');
}
