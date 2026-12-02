// LOOK-FX lighting probe (ngc/look-fx): one static puff with a symmetric (soft) texture 40 m ahead of a fixed camera against
// the sky; the sun direction fed to the sprite shader is FORCED to the camera's right, then its left, then behind the eye,
// and the puff's left / right halves are read back each time. Tells the sign of the view-space sun term and whether the
// sun term reaches the fragment at all.   node snap.mjs scenes/lookfx-probe.mjs
export default { name: 'lookfx-probe', seed: 1980, query: '?debug&auto&kb&peace&chase&res=0.6&nofog&rk=all', run: async h => {
  await h.waitFor("window.__G && __G.G.state==='play'", 60000);
  await h.eval('(__G.G.bench=true,1)');
  await h.eval(`(() => {
    const g = __G, r = g.renderer, orig = r.render.bind(r), T = g.THREE, a = new T.Vector3(), b = new T.Vector3();
    window.__grab = []; window.__grabReq = 0;
    r.render = (sc, cam) => { const C = window.__cam; if (C && cam === g.zCam) { a.set(...C.wp); b.set(...C.wt); cam.position.copy(a); cam.up.set(0, 1, 0); cam.lookAt(b); cam.updateMatrixWorld(); } orig(sc, cam);
      if (window.__grabReq > 0 && r.getRenderTarget() === null) { const gl = r.getContext(), w = gl.drawingBufferWidth, hh = gl.drawingBufferHeight, d = new Uint8Array(w * hh * 4);
        gl.readPixels(0, 0, w, hh, gl.RGBA, gl.UNSIGNED_BYTE, d); window.__grab.push({ w, h: hh, d }); window.__grabReq--; } };
    const B = g.HOME_B, wp = [B.x, Math.max(g.terrainH(B.x, B.z), 0) + 60, B.z], wt = [B.x, wp[1] + 14, B.z - 40];   // looking north (-z), slightly up: sky behind the puff
    window.__cam = { wp, wt };
    const H = g.H, y = wp[1] + 40; H.reset(new T.Vector3(wp[0], y, wp[2]), 0, false, 1);
    clearInterval(window.__hold); let prev = -1; window.__hold = setInterval(() => { if (g.war.time === prev) return; prev = g.war.time; H.pos.set(wp[0], y, wp[2]); H.vel.set(0, 0, 0); g.HI.setCollective(.47); }, 16);
    // the puff: symmetric soft texture (the add pool's), three on one point, long life
    g.fx.mix.uni.map.value = g.fx.add.uni.map.value;
    window.__puff = () => { for (let i = 0; i < 3; i++) g.fx.mix.spawn(wt[0], wt[1], wt[2], 0, 0, 0, 30, 10, 10, .4, .4, .4, 0.6, 0, 0, 0); };
    // force the sun the sprite shader sees: 'right' = camera +x (world), 'left', 'behind' (camera -> eye), 'real' = the light
    const look = g.fx.mix.uni; const sv = g.fx.setView; window.__force = null;
    g.fx.setView = (cam, hpx, fog, sun) => { sv(cam, hpx, fog, sun); if (window.__force && look.uSunW) { const m = cam.matrixWorld.elements; const x = new T.Vector3(m[0], m[1], m[2]).normalize(), z = new T.Vector3(m[8], m[9], m[10]).normalize();
      if (window.__force === 'right') look.uSunW.value.copy(x); else if (window.__force === 'left') look.uSunW.value.copy(x).negate(); else if (window.__force === 'behind') look.uSunW.value.copy(z); } };
    window.__box = (x0, y0, x1, y1) => { const Gs = window.__grab; if (!Gs.length) return null; let mean = 0, n = 0, maxL = 0;
      for (const G of Gs) { const { w, h, d } = G; let sum = 0; n = 0;
        for (let yy = Math.floor(h * y0); yy < Math.floor(h * y1); yy++) for (let x = Math.floor(w * x0); x < Math.floor(w * x1); x++) { const i = ((h - 1 - yy) * w + x) * 4, l = .299 * d[i] + .587 * d[i + 1] + .114 * d[i + 2]; sum += l; n++; if (l > maxL) maxL = l; }
        mean = sum / Math.max(1, n); }
      return { mean: +mean.toFixed(1), maxL: +maxL.toFixed(1), n, frames: Gs.length }; };
    window.__uni = () => ({ sunW: look.uSunW && look.uSunW.value.toArray().map(v => +v.toFixed(2)), sunC: look.uSunC.value.toArray(), ambU: look.uAmbU.value.toArray().map(v => +v.toFixed(2)), ambD: look.uAmbD.value.toArray(), cheap: look.uCheap.value, depthOn: look.uDepthOn.value, haze: Array.from(look.rkHaze.value) });
    return 1; })()`);
  await h.wait(1500);
  await h.eval('__puff()'); await h.wait(1500);
  await h.eval('__uni()', 'uniforms');
  const grab = async () => { await h.eval('(window.__grab = [], window.__grabReq = 2, 1)'); await h.wait(150); await h.waitFor('window.__grabReq <= 0', 20000); };
  for (const f of ['real', 'right', 'left', 'behind']) {
    await h.eval(`(window.__force = ${f === 'real' ? 'null' : "'" + f + "'"}, 1)`); await h.wait(300);
    await grab(); await h.shot('puff-sun-' + f);
    const L = await h.eval('__box(0.43, 0.42, 0.49, 0.58)', f + ': left half'), R = await h.eval('__box(0.51, 0.42, 0.57, 0.58)', f + ': right half');
    await h.logmsg(`${f}: left ${L && L.mean} right ${R && R.mean} (right - left = ${L && R ? (R.mean - L.mean).toFixed(1) : '?'})`);
    if (f === 'right') await h.expect(`${R && R.mean} > ${L && L.mean} + 8`, 'sun forced to the right: the right half is brighter by 8+');
    if (f === 'left') await h.expect(`${L && L.mean} > ${R && R.mean} + 8`, 'sun forced to the left: the left half is brighter by 8+');
  }
  await h.eval('(clearInterval(window.__hold), 1)');
} };
