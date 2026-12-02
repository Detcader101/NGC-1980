// C-130 flight deck glazing (c130model.js C130_GLAZING: panes traced from the T.O. three-view and photographs):
// the nose outside (side, head-on, three-quarter), then the inside at the views of the dated photographs.
//   node snap.mjs scenes/c130glazing.mjs
export default async function (h) {
  const stop = JSON.stringify({ eng: [0, 1, 2, 3].map(() => ({ N: 0, beta: 92.5 })), flap: 0, gear: 1, ramp: 0, door: [0, 0], ele: 0, ail: 0, rud: 0, steer: 0, jumpLight: 'off' });
  await h.goto('dev/c130-model.html?ui=0'); await h.waitFor('window.__P', 30000);
  for (const [name, cam] of [['ext_side', '1.5708,0.04,9,0,0.6,-10.6'], ['ext_headon', '3.1416,0.02,13,0,0.4,-11.0'], ['ext_front34', '2.45,0.12,11,0,0.6,-10.6'], ['ext_above34', '2.2,0.5,10,0,0.8,-10.4'], ['ext_headon_close', '3.1416,0.08,5.5,0,0.6,-11.0'], ['ext_side_close', '1.5708,0.02,5,0,0.6,-10.4']]) {
    await h.eval(`(() => { const P = __P, [y, p, d, x, yy, z] = '${cam}'.split(',').map(Number); Object.assign(P.cam, { yaw: y, pitch: p, dist: d }); P.cam.t.set(x, yy, z); Object.assign(P.S, ${stop}); return 1; })()`);
    await h.wait(700); await h.shot(name);
  }
  await h.goto('dev/c130.html?start=air&view=deck&res=0.7&ui=0');
  await h.waitFor('window.__C && __C.S.tas > 10', 30000); await h.wait(2000);
  const at = async (name, p, look, fov) => { await h.eval(`(__C.camLocal = { p: ${JSON.stringify(p)}, look: ${JSON.stringify(look)}, fov: ${fov} }, 1)`); await h.wait(900); await h.shot(name); };
  await at('in_match_mc130h_2014', [-0.3, 1.5, -8.95], [0.2, 0.9, -10.9], 88);      // MC-130H "Pilot's view" 2014: the engineer's place, wide lens
  await at('in_match_rnzaf_1998', [-0.85, 1.25, -9.3], [0.15, 0.85, -10.75], 72);      // RNZAF NZ7005 1998: behind and left of the pilot
  await at('in_match_lc130_1996', [0.0, 1.52, -9.36], [0.0, 1.0, -11.0], 66);         // LC-130 1996: from behind the seats, centre
  await at('in_pilot_eye_up', [-0.42, 1.0, -9.78], [-0.3, 1.45, -10.6], 70);          // the pilot looking up: overhead and the upper windows
  await at('in_pilot_eye_left', [-0.42, 1.0, -9.78], [-1.6, 0.9, -10.2], 70);          // the side windows
  await at('in_crew_copilot', [-0.42, 1.0, -9.78], [0.42, 0.9, -9.6], 60);             // the copilot from the left seat (look-people aircrew, headset)
  await at('in_crew_fe_nav', [-0.9, 1.3, -9.75], [0.55, 0.85, -8.6], 75);              // the flight engineer and the navigator behind
  await at('in_crew_nav', [0.15, 1.45, -7.75], [1.2, 0.7, -8.5], 72);                // the navigator at his table, over his shoulder from the bunks
  await h.eval(`(__C.camLocal = null, __C.head.yaw = 0, __C.head.pitch = 0, 1)`); await h.wait(800); await h.shot('in_pilot_eye_forward');
}
