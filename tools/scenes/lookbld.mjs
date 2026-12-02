// ngc/look-buildings: the towns and villages close up, on the dev world page (game/dev/world.html), so a building pass
// can be judged shot by shot: a street on foot, a facade close, the roofs from 50 m (Huey), the church, the pub, a shop
// row, a cottage, the harbour and its pier, a barn, the lighthouse, and the town from 250 / 600 m (the LOD band).
//   from tools/: node snap.mjs scenes/lookbld.mjs --name lookbld          (RK=0 for the classic look, XQ=&lod=far ...)
//   ONLY=house_front,church to take a subset
const RK = process.env.RK ?? 'all', XQ = process.env.XQ || '', ONLY = (process.env.ONLY || '').split(',').filter(Boolean);
// [focus, setup js returning truthy] - __at(type, n, dist, eyeH, offRight, lookY, turn)
const SHOTS = [
  ['town', 'house_front', `__at('house', 0, 7, 1.7, -2, 3)`],
  ['town', 'house_close', `__at('house', 1, 2.6, 1.7, 1.2, 2.0)`],
  ['town', 'terrace_street', `__at('terrace', 0, 10, 1.7, -9, 3.5)`],
  ['town', 'terrace_front', `__at('terrace', 1, 6, 1.7, 0, 4)`],
  ['town', 'shop_front', `__at('shop', 0, 5, 1.7, 1, 2.5)`],
  ['town', 'pub', `__at('pub', 0, 8, 1.7, 0, 3)`],
  ['town', 'roofs_50m', `__at('terrace', 0, 30, 45, 0, 0)`],
  ['town', 'house_back', `__at('house', 0, 8, 1.7, 1, 3, Math.PI)`],
  ['town', 'house_side', `__at('house', 2, 7, 1.7, 0, 3, Math.PI / 2)`],
  ['village', 'church', `__at('church', 0, 22, 1.7, 6, 7)`],
  ['village', 'church_door', `__at('church', 0, 6, 1.7, -2, 2.5)`],
  ['village', 'cottage', `__at('cottage', 0, 6, 1.7, 1.5, 2.2)`],
  ['village', 'village_50m', `(__view(35, 30, 120), true)`],
  ['harbour', 'harbour', `(__view(200, 12, 70), true)`],
  ['harbour', 'boatshed', `__at('boatshed', 0, 8, 1.7, 2, 2)`],
  ['farm', 'barn', `__at('barn', 0, 12, 1.7, 3, 3)`],
  ['town', 'town_250m', `(__view(35, 22, 250), true)`],
  ['town', 'town_600m', `(__view(35, 15, 600), true)`],
];
export default async function (h) {
  let cur = null;
  for (const [focus, name, js] of SHOTS) {
    if (ONLY.length && !ONLY.includes(name)) continue;
    if (cur !== focus) { await h.goto(`dev/world.html?focus=${focus}&rk=${RK}&size=900${XQ}`); await h.waitFor('window.__ready === true', 60000); await h.wait(800); cur = focus; }
    const ok = await h.eval(js, name);
    await h.wait(500);
    if (ok) await h.shot(name);
  }
  await h.eval('window.__stats', 'stats');
}
