// Heavy-drop rigging turntable (dev/heavydrop.html): the Type V platform, honeycomb, tie-downs and parachute stand under
// each vehicle, one in the C-130's hold, and a G-11A.   node snap.mjs scenes/heavydrop.mjs
export default async function (h) {
  for (const [t, cam] of [['m151', '2.3,0.35,8,0,0.8,0'], ['m35', '2.3,0.3,13,0,1,0'], ['m113', '2.3,0.3,12,0,1,0'], ['m35', '1.5708,0.02,11,0,0.6,0']]) {
    await h.goto(`dev/heavydrop.html?type=${t}&cam=${cam}`); await h.waitFor('window.__H', 20000); await h.wait(1200); await h.shot(`rig_${t}_${cam.split(',')[0]}`);
  }
  await h.goto('dev/heavydrop.html?type=m35&cam=0.55,0.06,13,0,1.2,4&hold=1'); await h.waitFor('window.__H', 20000); await h.wait(1500); await h.shot('rig_m35_in_hold');
  await h.goto('dev/heavydrop.html?type=m151&cam=0.4,0.2,4,1.1,0.1,1&'); await h.waitFor('window.__H', 20000); await h.wait(1200); await h.shot('platform_rail_detail');
  await h.goto('dev/heavydrop.html?type=m151&g11=1&cam=2.3,0.4,70,0,20,-30'); await h.waitFor('window.__H', 20000); await h.wait(1200); await h.shot('g11a');
  await h.eval(`(() => { const P = __H.P, b = new __H.THREE.Box3().setFromObject(P.group); return { w: +(b.max.x - b.min.x).toFixed(3), top: +b.max.y.toFixed(2) }; })()`);
}
