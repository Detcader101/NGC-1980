// LOOK-CARRIER SKY (ngc/look-carrier): the SKY CARRIER's helm on the rebuilt bridge - land on her, Tab, then the
// controls' signs: W walks the telegraph ahead (the lee helm's four handles go toward the bow), D turns the wheel to
// starboard (clockwise seen by the helmsman, the rudder angle needle to the green side). node snap.mjs scenes/lookcarriersky.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.6');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed && __G.H.rpm > 0.9", 60000);
  await h.eval("(dispatchEvent(new KeyboardEvent('keydown', { code: 'Digit6', key: '^', shiftKey: true })), dispatchEvent(new KeyboardEvent('keyup', { code: 'Digit6', key: '^', shiftKey: true })), 1)");
  await h.waitFor('__G.war.carrier.sky && __G.war.carrier.sky.up && __G.war.carrier.p.y > 30', 180000);
  await h.waitFor('__G.H.landed', 60000);
  await h.key('tap', 'Tab'); await h.wait(1500);
  await h.expect('__G.helm.active && __G.helm.bridgeView', 'on the bridge');
  await h.wait(1200); await h.shot('sky-helm-forward');
  await h.eval('(() => { const S = __G.war.carrier.sky, I = __G.war.carrier.interior; return { tel: S.telV, helm: S.helmV, wheel: I.wheel.rotation.z, eot: I.bridge.eot[0].rotation.x }; })()');
  await h.key('down', 'KeyW'); await h.wait(3000); await h.key('up', 'KeyW');
  await h.key('down', 'KeyD'); await h.wait(1800); await h.key('up', 'KeyD');
  await h.wait(400);
  await h.eval('(() => { const S = __G.war.carrier.sky, I = __G.war.carrier.interior; return window.__sg = { tel: S.telV, helm: S.helmV, wheel: I.wheel.rotation.z, eot: I.bridge.eot[0].rotation.x }; })()');
  await h.expect('__sg.tel > 0.1 && __sg.eot < -0.05', 'W: the telegraph ahead, the handles toward the bow (rotation.x < 0 tips them to -z)');
  await h.expect('__sg.helm > 0.05 && __sg.wheel < -0.05', 'D: the wheel to starboard (clockwise seen from aft: rotation.z < 0)');
  await h.eval('(__G.head.pitch = -0.45, __G.head.yaw = -0.35, 1)'); await h.wait(900); await h.shot('sky-helm-controls-moved');
  await h.eval('(__G.head.pitch = -0.3, __G.head.yaw = 0.15, 1)'); await h.wait(900); await h.shot('sky-helm-sill-console');
  await h.eval('(__G.head.pitch = 0, __G.head.yaw = 0, 1)');
  await h.key('tap', 'KeyV'); await h.wait(1500); await h.shot('sky-helm-outside');
  await h.key('tap', 'KeyV'); await h.wait(600);
  await h.key('tap', 'Tab'); await h.wait(800);
  await h.expect('!__G.helm.active', 'Tab leaves the helm');
}
