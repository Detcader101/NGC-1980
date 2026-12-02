// (ngc/look-tomcat-2) why tomcatcockpit.mjs could not hover the throttle finger lifts, STAB AUG and the sweep handle:
// its __aim() took the interior-frame eye (0, 1.04, -5.45) for airframe coordinates (0.66 m too high, 1.42 m too far
// forward), so controls over the left shoulder (1.8 rad left, 0.8 down from the real eye) were aimed at 0.3 rad left and
// projected outside the frame; the ray to the off-screen cursor still hit them, so the hint and the clicks worked while
// the "on screen" waits failed. This probe aims at the same controls on the hot jet on the cat three ways (timer hold +
// interior eye = the old scene; hold in TP.cockpitCam + interior eye; hold in TP.cockpitCam + airframe eye = the fixed
// scene), puts the cursor on each and reads back the control's screen position, the hint line and the head the camera
// used. Measured 2026-11-03 (run 09-42-56): the hold makes no difference (the camera used the aimed head both ways); the
// eye does (thrR at NDC (-0.82, -1.46) with the interior eye, (0.05, -0.40) with the airframe eye). ~6 minutes headless.
//   CHROME_PATH=... node snap.mjs scenes/tomcathover.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.6');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.H.landed", 20000); await h.wait(1200);
  await h.key('tap', 'Digit8'); await h.wait(600);
  await h.expect('__G.G.craft === "tomcat" && __G.tomcatC.TP.A.cat');
  await h.eval('(window.T = __G.tomcatC.TP, window.A = T.A, window.C = T.cockpit, __G.cockpitCam = true, 1)');
  await h.eval(`(window.__box = id => C.hitBoxes.find(o => o.userData.sw === id),
    window.__dir = (id, eye) => { const b = __box(id), p = new __G.THREE.Vector3(); b.getWorldPosition(p); const d = p.sub(eye).applyQuaternion(A.q.clone().invert()).normalize(); return [Math.atan2(-d.x, -d.z), Math.max(-1.1, Math.min(0.8, Math.asin(d.y) + 0.14))]; },
    window.__ndc = id => { const b = __box(id), p = new __G.THREE.Vector3(); b.getWorldPosition(p); p.project(__G.zCam); dispatchEvent(new MouseEvent('mousemove', { clientX: (p.x + 1) / 2 * innerWidth, clientY: (1 - p.y) / 2 * innerHeight })); return [+p.x.toFixed(2), +p.y.toFixed(2)]; },
    window.__camHead = null, window.__cc0 = T.cockpitCam, window.__hy = null, window.__hold = 'timer',
    T.cockpitCam = (cam, dt, head) => { if (__hold === 'cam' && __hy) { head.yaw = __hy[0]; head.pitch = __hy[1]; } __camHead = [+head.yaw.toFixed(2), +head.pitch.toFixed(2)]; return __cc0(cam, dt, head); },
    window.__hyI = setInterval(() => { if (__hold === 'timer' && __hy) { __G.head.yaw = __hy[0]; __G.head.pitch = __hy[1]; } }, 5), 1)`);
  const ids = ['crankR', 'thrR', 'sasP', 'emerAft', 'mc'];
  for (const hold of ['timer', 'cam']) {
    for (const eye of ['interior', 'airframe']) {
      if (hold === 'timer' && eye === 'airframe') continue;   // the old scene: timer hold, interior-frame eye
      await h.eval(`(__hold = '${hold}', 1)`);
      for (const id of ids) {
        await h.eval(`(__hy = __dir('${id}', ${eye === 'interior' ? 'A.worldPoint([0, 1.04, -5.45])' : 'A.worldPoint(C.TEYE[0].toArray())'}), 1)`);
        await h.wait(500);
        await h.eval(`__ndc('${id}')`); await h.wait(400);
        const r = await h.eval(`({ hold: '${hold}', eye: '${eye}', id: '${id}', aim: __hy.map(v => +v.toFixed(2)), camHead: __camHead, ndc: __ndc('${id}'), hint: document.getElementById('hint').textContent.slice(0, 60) })`);
        const label = (await h.eval(`__box('${id}').userData.label`)) || '';
        if (hold === 'cam' && eye === 'airframe') {
          await h.expect(`Math.abs(__ndc('${id}')[0]) < 1 && Math.abs(__ndc('${id}')[1]) < 1`, `${id} on screen with the head held in the camera`);
          await h.expect(`document.getElementById('hint').textContent.startsWith(${JSON.stringify(label)})`, `${id} hovered`);
          await h.shot(`cam-hold-${id}`);
        } else if (id === 'thrR') await h.shot(`${hold}-hold-${eye}-eye-thrR`);
      }
      await h.eval('(__hy = null, 1)'); await h.wait(300);
    }
  }
  await h.eval('(__hy = null, clearInterval(__hyI), T.cockpitCam = __cc0, 1)');
}
