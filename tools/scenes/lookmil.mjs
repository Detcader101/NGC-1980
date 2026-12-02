// look-buildings (military): the faction structures drawn into the renderkit dev page, each kind in each state, with
// fixed close / user / mid views, and triangle counts per structure. RK=0|all, XQ=extra query, VIEWS=a,b (subset).
//   from tools/: node snap.mjs scenes/lookmil.mjs --name lookmil ; RK=0 node snap.mjs scenes/lookmil.mjs --name lookmil-off
const RK = process.env.RK ?? 'all', XQ = process.env.XQ || '';
// [kind, column x, camera xyz (relative), target xyz (relative)]; kind rows z = 0/70/140/210; columns x = 0 ours,
// 50 RUNAWAY, 100 ours damaged, 150 ours destroyed, 200 neutral
const V = {
  hq_user: ['hq', 0, [1.5, 1.7, 17], [0, 1.6, 5]], hq_close: ['hq', 0, [3.2, 1.6, 9.6], [1.5, 1.2, 6.5]], hq_bags: ['hq', 0, [-1.5, 1.2, 9.6], [-3.5, 0.5, 7.4]],
  hq_mid: ['hq', 0, [14, 7, 26], [0, 2, 0]], hq_back: ['hq', 0, [-14, 6, -18], [0, 3, 0]], hq_fence: ['hq', 0, [-18, 2.2, -16], [-12, 1.5, -10]],
  hq_rw: ['hq', 50, [12, 6, 24], [0, 5, 0]], hq_rw_close: ['hq', 50, [5, 2, 10], [0, 3, 0]], hq_dmg: ['hq', 100, [12, 5, 22], [0, 2, 0]], hq_dead: ['hq', 150, [12, 5, 22], [0, 1, 0]], hq_civ: ['hq', 200, [10, 4, 20], [0, 2, 0]],
  fuel: ['fuel', 0, [16, 7, 18], [0, 2, 0]], fuel_close: ['fuel', 0, [4, 1.7, 7], [-1, 2, 0]], fuel_rw: ['fuel', 50, [14, 8, 18], [0, 6, 0]], fuel_dead: ['fuel', 150, [14, 6, 16], [0, 1, 0]],
  depot: ['factory', 0, [14, 6, 20], [0, 2, 0]], quonset_close: ['factory', 0, [-2.5, 1.7, 9.5], [-5, 2, 3]], quonset_side: ['factory', 0, [-12, 2.0, 2], [-5, 2.2, -1]], depot_rw: ['factory', 50, [16, 8, 20], [0, 3, 0]], depot_dead: ['factory', 150, [14, 6, 18], [0, 1, 0]],
  radar: ['radar', 0, [10, 4, 12], [0, 3, 0]], radar_close: ['radar', 0, [4.2, 1.7, 5.5], [0, 2.2, 0]], radar_rw: ['radar', 50, [12, 6, 16], [0, 8, 0]], radar_dead: ['radar', 150, [10, 5, 12], [0, 1, 0]],
};
const EXTRA = { pad: [[6, 1.7, -50], [0, 0.5, -60]], collar1: [[72, 5, -45], [60, 0, -60]], collar2: [[122, 7, -42], [110, 1, -60]], aa: [[160, 5, -46], [160, 0.5, -60]], pylon: [[208, 4, -50], [200, 6, -60]] };
export default async function (h) {
  await h.goto(`dev/renderkit.html?still&rk=${RK}${XQ}`);
  await h.wait(1500);
  await h.eval(`(async () => {
    const T = await import('three');
    const S = await import('../js/world/structures.js');
    S.setStructGround(() => 0);
    const r = new T.WebGLRenderer({ antialias: true }); r.setSize(1280, 720, false); r.setPixelRatio(1);
    const c = r.domElement; c.style.cssText = 'position:fixed;left:0;top:0;width:1280px;height:720px;z-index:99'; document.body.appendChild(c);
    const s = new T.Scene(); s.background = new T.Color(0x9fb6c8); s.fog = new T.Fog(0x9fb6c8, 250, 900);
    s.add(new T.HemisphereLight(0xcfe6ff, 0x4a5a34, 0.9)); const sun = new T.DirectionalLight(0xfff0d0, 1.1); sun.position.set(0.5, 1, 0.3); s.add(sun);
    const ground = new T.Mesh(new T.PlaneGeometry(1200, 1200).rotateX(-Math.PI / 2), new T.MeshLambertMaterial({ color: 0x4a6a34 })); ground.position.y = -0.02; s.add(ground);
    const kinds = ['hq', 'fuel', 'factory', 'radar'], cols = [[1, 'intact'], [2, 'intact'], [1, 'damaged'], [1, 'destroyed'], [0, 'intact']], tris = {};
    const vis = m => { for (let p = m; p; p = p.parent) if (p.visible === false) return false; return true; };
    const count = o => { o.updateMatrixWorld(true); let n = 0; o.traverse(m => { if (m.isMesh && vis(m)) n += (m.geometry.index ? m.geometry.index.count : m.geometry.attributes.position.count) / 3; }); return Math.round(n); };
    const all = [];
    kinds.forEach((k, row) => cols.forEach(([side, cond], ci) => {
      const g = S.buildFactionStructure(k, side); g.position.set(ci * 50, 0, row * 70); s.add(g); all.push(g);
      g.userData.state.grow = 1; g.userData.attach({ fx: null, s: { I: { pad: null, structs: [] } } }); g.userData.tick(0.016, 1);
      if (cond === 'damaged') g.userData.onHp(0.4); if (cond === 'destroyed') g.userData.setState('destroyed');
      tris[k + ':' + side + ':' + cond] = count(g);
    }));
    const pd = S.buildPadDressing(); pd.position.set(0, 0, -60); s.add(pd); tris.pad = count(pd);
    const c1 = S.buildShaftCollar(); c1.position.set(60, 0, -60); c1.userData.setSide(1); s.add(c1); tris.collar1 = count(c1);
    const c2 = S.buildShaftCollar(); c2.position.set(110, 0, -60); c2.userData.setSide(2); s.add(c2); tris.collar2 = count(c2);
    const aa = S.buildAASite(() => 0, [[160, -60, Math.PI / 2]]); aa.userData.setSide(1); s.add(aa); tris.aa1 = count(aa);
    const py = S.buildRWPylon(); py.position.set(200, 0, -60); s.add(py); tris.pylon = count(py);
    const cam = new T.PerspectiveCamera(62, 1280 / 720, 0.1, 1500), V = ${JSON.stringify(V)}, E = ${JSON.stringify(EXTRA)};
    const KI = { hq: 0, fuel: 1, factory: 2, radar: 3 };
    window.__look = key => { let p, t; if (V[key]) { const [k, x0, cp, tp] = V[key], z0 = KI[k] * 70; p = [cp[0] + x0, cp[1], cp[2] + z0]; t = [tp[0] + x0, tp[1], tp[2] + z0]; } else [p, t] = E[key];
      for (const g of all) g.userData.tick(0.016, 2);
      cam.position.set(...p); cam.lookAt(...t); r.render(s, cam); return key; };
    window.__tris = tris; return tris; })()`, 'setup');
  const only = process.env.VIEWS ? process.env.VIEWS.split(',') : null;
  for (const k of [...Object.keys(V), ...Object.keys(EXTRA)]) { if (only && !only.includes(k)) continue; await h.eval(`__look('${k}')`); await h.wait(150); await h.shot(k); }
}
